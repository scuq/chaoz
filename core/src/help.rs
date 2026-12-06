//! Help requests (F036, ADR-030): a note asks an AI agent for help. The request is a map in the
//! Loro document of the note, so it syncs and merges with the text changes of the note, and the
//! right to write the note is the right to change its request. Each write sets each field, so a
//! merge of two writes takes all fields from one of them.
//! The table `help` keeps the state of each request for the list of open requests.

use crate::{Error, ItemId, Result, Store};
use loro::LoroValue;
use rusqlite::{OptionalExtension, params};

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS help(item INTEGER PRIMARY KEY, state INTEGER NOT NULL) WITHOUT ROWID;
";

/// The name of the map in the Loro document of a note.
pub(crate) const REQUEST: &str = "request";

/// The state of a help request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RequestState {
    /// Asked, and no agent took it.
    Open = 0,
    /// An agent works on it.
    Taken = 1,
    /// An agent finished it with an answer.
    Done = 2,
    /// The user canceled it.
    Canceled = 3,
}

impl RequestState {
    pub fn name(self) -> &'static str {
        match self {
            RequestState::Open => "open",
            RequestState::Taken => "taken",
            RequestState::Done => "done",
            RequestState::Canceled => "canceled",
        }
    }

    fn from_name(s: &str) -> Self {
        match s {
            "taken" => RequestState::Taken,
            "done" => RequestState::Done,
            "canceled" => RequestState::Canceled,
            _ => RequestState::Open,
        }
    }
}

/// A help request of a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpRequest {
    /// What the user asks the agent to do.
    pub text: String,
    /// The name of the user who asked.
    pub asked_by: String,
    pub asked_ms: u64,
    pub state: RequestState,
    /// The name of the agent that took or finished the request.
    pub agent: String,
    /// The time of the last change of the state.
    pub changed_ms: u64,
    /// The answer of the agent.
    pub answer: String,
    /// The versions of the note that the agent made (F034), the oldest first.
    pub versions: Vec<u64>,
}

impl Store {
    /// The help request of a note, or None if the note never had one.
    pub fn help_request(&mut self, note: ItemId) -> Result<Option<HelpRequest>> {
        let rowid = self.rowid(note)?;
        let m = self.doc(rowid)?.doc.get_map(REQUEST);
        if m.is_empty() {
            return Ok(None);
        }
        let text = |k: &str| match m.get(k).map(|v| v.get_deep_value()) {
            Some(LoroValue::String(s)) => s.to_string(),
            _ => String::new(),
        };
        let num = |k: &str| match m.get(k).map(|v| v.get_deep_value()) {
            Some(LoroValue::I64(n)) => n.max(0) as u64,
            _ => 0,
        };
        Ok(Some(HelpRequest {
            text: text("text"),
            asked_by: text("asked_by"),
            asked_ms: num("asked_ms"),
            state: RequestState::from_name(&text("state")),
            agent: text("agent"),
            changed_ms: num("changed_ms"),
            answer: text("answer"),
            versions: text("versions").split(',').filter_map(|s| s.parse().ok()).collect(),
        }))
    }

    /// Asks for help on a note: a new open request replaces the request before it.
    pub fn ask_help(&mut self, note: ItemId, text: &str, asked_by: &str) -> Result<()> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Request("the request has no text".into()));
        }
        let now = self.hlc.wall_now() as u64;
        self.write_request(
            note,
            &HelpRequest {
                text: text.to_string(),
                asked_by: asked_by.to_string(),
                asked_ms: now,
                state: RequestState::Open,
                agent: String::new(),
                changed_ms: now,
                answer: String::new(),
                versions: Vec::new(),
            },
        )
    }

    /// An agent takes the open request of a note. Fails if the request is not open.
    pub fn take_help(&mut self, note: ItemId, agent: &str) -> Result<HelpRequest> {
        let mut r = self.help_request(note)?.ok_or(Error::Request("the note has no request".into()))?;
        if r.state != RequestState::Open {
            return Err(Error::Request(format!("the request is {}", r.state.name())));
        }
        r.state = RequestState::Taken;
        r.agent = agent.to_string();
        r.changed_ms = self.hlc.wall_now() as u64;
        self.write_request(note, &r)?;
        Ok(r)
    }

    /// An agent finishes the request of a note with an answer and the versions that it made.
    /// Fails if the request is done or canceled.
    pub fn finish_help(&mut self, note: ItemId, agent: &str, answer: &str, versions: &[u64]) -> Result<HelpRequest> {
        let mut r = self.help_request(note)?.ok_or(Error::Request("the note has no request".into()))?;
        if matches!(r.state, RequestState::Done | RequestState::Canceled) {
            return Err(Error::Request(format!("the request is {}", r.state.name())));
        }
        r.state = RequestState::Done;
        r.agent = agent.to_string();
        r.answer = answer.trim().to_string();
        r.versions = versions.to_vec();
        r.changed_ms = self.hlc.wall_now() as u64;
        self.write_request(note, &r)?;
        Ok(r)
    }

    /// The user cancels the request of a note, in any state. With no request, nothing changes.
    pub fn cancel_help(&mut self, note: ItemId) -> Result<()> {
        let Some(mut r) = self.help_request(note)? else { return Ok(()) };
        if r.state == RequestState::Canceled {
            return Ok(());
        }
        r.state = RequestState::Canceled;
        r.changed_ms = self.hlc.wall_now() as u64;
        self.write_request(note, &r)
    }

    /// The notes with an open request that are not in the trash, the oldest request first.
    pub fn open_requests(&self, limit: usize) -> Result<Vec<ItemId>> {
        let v = self
            .db
            .prepare_cached(
                "SELECT i.id FROM help h JOIN items i ON i.rowid = h.item
                 WHERE h.state = 0 AND i.parent = x'00000000000000000000000000000000'
                 ORDER BY i.rowid LIMIT ?1",
            )?
            .query_map([limit as i64], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// The state of the request of a note, from the table: a read with no document.
    pub fn request_state(&self, note: ItemId) -> Result<Option<RequestState>> {
        Ok(self
            .db
            .prepare_cached("SELECT h.state FROM help h JOIN items i ON i.rowid = h.item WHERE i.id = ?1")?
            .query_row([note], |r| r.get::<_, i64>(0))
            .optional()?
            .map(state_of))
    }

    fn write_request(&mut self, note: ItemId, r: &HelpRequest) -> Result<()> {
        self.batch(|s| {
            match s.get(note)?.parent {
                Some(p) if p == ItemId::ROOT => {}
                _ => return Err(Error::Request("only a note has a request".into())),
            }
            s.writable(note)?;
            let rowid = s.rowid(note)?;
            let c = s.doc(rowid)?;
            let m = c.doc.get_map(REQUEST);
            m.insert("text", r.text.as_str())?;
            m.insert("asked_by", r.asked_by.as_str())?;
            m.insert("asked_ms", r.asked_ms as i64)?;
            m.insert("state", r.state.name())?;
            m.insert("agent", r.agent.as_str())?;
            m.insert("changed_ms", r.changed_ms as i64)?;
            m.insert("answer", r.answer.as_str())?;
            m.insert("versions", r.versions.iter().map(u64::to_string).collect::<Vec<_>>().join(",").as_str())?;
            c.doc.commit();
            s.persist(rowid, true)?;
            Ok(())
        })
    }
}

fn state_of(n: i64) -> RequestState {
    match n {
        1 => RequestState::Taken,
        2 => RequestState::Done,
        3 => RequestState::Canceled,
        _ => RequestState::Open,
    }
}

/// Writes the state of the request of a document to the table `help`, after each change of the
/// document. A document with no request has no row.
pub(crate) fn index(db: &rusqlite::Connection, rowid: i64, doc: &loro::LoroDoc) -> Result<()> {
    let m = doc.get_map(REQUEST);
    if m.is_empty() {
        return Ok(());
    }
    let state = match m.get("state").map(|v| v.get_deep_value()) {
        Some(LoroValue::String(s)) => RequestState::from_name(&s),
        _ => RequestState::Open,
    };
    db.prepare_cached("INSERT OR REPLACE INTO help(item, state) VALUES(?1, ?2)")?.execute(params![rowid, state as u8])?;
    Ok(())
}
