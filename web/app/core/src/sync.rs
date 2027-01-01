//! The sync of the web client with the server (F054).
//!
//! The steps are those of `chaoz_sync::proto`, which the app and the command-line tool use
//! too. The requests come from the worker: `request(method, path, body)` gives a promise of
//! `{ status, total, body }`, with the token of the device and a new token after an answer 401.
//! No step keeps the store while it waits for the server, so the worker answers the calls of
//! the page during a sync.

use crate::{err, store};
use chaoz_core::{ItemId, Store};
use chaoz_sync::proto::{self, FETCH_AT_ONCE, PART, Pushed};
use chaoz_sync::{Fetched, Report};
use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use std::cell::Cell;
use std::sync::Mutex;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

thread_local! {
    /// True while the worker closes: a sync that runs ends before its next request.
    static STOP: Cell<bool> = const { Cell::new(false) };
}

/// Ends a sync that runs, before its next request. The worker calls this before it closes the
/// store, and `sync_resume` before the next sync.
#[wasm_bindgen]
pub fn sync_stop() {
    STOP.with(|s| s.set(true));
}

#[wasm_bindgen]
pub fn sync_resume() {
    STOP.with(|s| s.set(false));
}

/// The requests of one sync.
struct Server<'a> {
    request: &'a Function,
    /// Reads the file of an attachment: a promise of its bytes, or of null.
    read: Option<&'a Function>,
    progress: Option<&'a Function>,
}

struct Answer {
    status: u16,
    /// The size of a whole attachment, from the header x-chaoz-total.
    total: u64,
    body: Vec<u8>,
}

impl Server<'_> {
    async fn call(&self, method: &str, path: &str, body: Option<&[u8]>) -> Result<Answer, JsValue> {
        if STOP.with(|s| s.get()) {
            return Err(err("the sync stopped"));
        }
        let body = body.map_or(JsValue::NULL, |b| Uint8Array::from(b).into());
        let promise: Promise = self.request.call3(&JsValue::NULL, &method.into(), &path.into(), &body)?.dyn_into()?;
        let answer = JsFuture::from(promise).await?;
        let get = |key: &str| Reflect::get(&answer, &key.into());
        Ok(Answer {
            status: get("status")?.as_f64().unwrap_or(0.0) as u16,
            total: get("total")?.as_f64().unwrap_or(0.0) as u64,
            body: get("body")?.dyn_into::<Uint8Array>().map(|b| b.to_vec()).unwrap_or_default(),
        })
    }

    async fn get_ok(&self, path: &str) -> Result<Vec<u8>, JsValue> {
        let a = self.call("GET", path, None).await?;
        if a.status != 200 {
            return Err(err(proto::server_error(a.status, &a.body)));
        }
        Ok(a.body)
    }

    fn progress(&self, step: &str, done: usize, of: usize) {
        let Some(progress) = self.progress else { return };
        let _ = progress.call3(&JsValue::NULL, &step.into(), &(done as u32).into(), &(of as u32).into());
    }
}

/// Sends the changes of this device, as `Client::push` of the app does.
async fn push(server: &Server<'_>, store: &Mutex<Store>, origin: &str, report: &mut Report) -> Result<(), JsValue> {
    let plan = proto::push_plan(store, origin).map_err(err)?;
    let of = plan.notes.len();
    for (k, note) in plan.notes.into_iter().enumerate() {
        server.progress("send", k, of);
        let Some(batch) = proto::push_batch(store, note, plan.sent).map_err(err)? else { continue };
        let a = server.call("POST", &format!("/v1/sync/notes/{note}"), Some(&batch)).await?;
        match proto::pushed(a.status, &a.body).map_err(err)? {
            Pushed::Sent(usage) => {
                report.sent += 1;
                report.usage = usage.or(report.usage);
                match send_attachments(server, store, origin, note).await {
                    Ok(n) => report.attachments_sent += n,
                    Err(Full(message)) => {
                        report.full = true;
                        report.waiting.push(format!("{note}: {message}"));
                    }
                    Err(Other(e)) => return Err(e),
                }
            }
            Pushed::NoRight => {
                let snapshot = server.call("GET", &format!("/v1/sync/notes/{note}/snapshot"), None).await?;
                proto::take_back(store, note, plan.sent, (snapshot.status == 200).then_some(snapshot.body.as_slice())).map_err(err)?;
                report.refused.push(note);
            }
            Pushed::Waiting { full, reason } => {
                report.full |= full;
                report.waiting.push(format!("{note}: {reason}"));
            }
        }
    }
    if let Some(personal) = proto::personal_batch(store, plan.sent).map_err(err)? {
        let a = server.call("POST", "/v1/sync/personal", Some(&personal)).await?;
        report.waiting.extend(proto::personal_pushed(a.status, &a.body).map_err(err)?);
    }
    if report.waiting.is_empty() {
        proto::push_done(store, origin, plan.version).map_err(err)?;
    }
    Ok(())
}

/// Why the attachments of a note did not go: the storage is full, or an other error.
enum SendError {
    Full(String),
    Other(JsValue),
}
use SendError::{Full, Other};

impl From<JsValue> for SendError {
    fn from(e: JsValue) -> Self {
        Other(e)
    }
}

/// Sends the attachments of a note that the server does not have, in parts.
async fn send_attachments(server: &Server<'_>, store: &Mutex<Store>, origin: &str, note: ItemId) -> Result<usize, SendError> {
    let mut sent = 0;
    for hash in proto::attachments_to_send(store, origin, note).map_err(err)? {
        let have = server.call("GET", &format!("/v1/sync/attachments/{hash}?note={note}&length=0"), None).await?;
        if have.status == 404 {
            let Some(read) = server.read else { continue };
            let promise: Promise = read.call1(&JsValue::NULL, &hash.as_str().into())?.dyn_into().map_err(|_| err("read gives no promise"))?;
            // The file is not there: a write that did not end. The attachment waits.
            let Ok(bytes) = JsFuture::from(promise).await?.dyn_into::<Uint8Array>() else { continue };
            let bytes = bytes.to_vec();
            let total = bytes.len() as u64;
            let mut offset = 0u64;
            loop {
                let end = (offset + PART).min(total);
                let path = format!("/v1/sync/attachments/{hash}?note={note}&offset={offset}&total={total}");
                let a = server.call("PUT", &path, Some(&bytes[offset as usize..end as usize])).await?;
                if a.status == proto::STATUS_FULL {
                    return Err(Full(proto::server_error(a.status, &a.body).to_string()));
                }
                if a.status != 200 {
                    return Err(Other(err(proto::server_error(a.status, &a.body))));
                }
                offset = end;
                if offset >= total {
                    break;
                }
            }
            sent += 1;
        } else if have.status != 200 {
            continue;
        }
        proto::attachment_sent(store, origin, &hash).map_err(err)?;
    }
    Ok(sent)
}

/// Gets the changes of the server, as `Client::fetch` of the app does.
async fn fetch(server: &Server<'_>, store: &Mutex<Store>, origin: &str) -> Result<Fetched, JsValue> {
    let got = proto::got(store, origin).map_err(err)?;
    let list = proto::changed(&server.get_ok(&format!("/v1/sync/notes?since={got}")).await?).map_err(err)?;
    let mut fetched = Fetched::start(&list);
    let of = list.notes.len();
    for (k, note) in list.notes.iter().enumerate() {
        server.progress("get", k, of);
        fetched.add_note(&server.get_ok(&format!("/v1/sync/notes/{note}?since={got}")).await?).map_err(err)?;
    }
    fetched.set_personal(&server.get_ok(&format!("/v1/sync/personal?since={got}")).await?).map_err(err)?;
    let shared = proto::shared_list(&server.get_ok("/v1/sync/shared").await?).map_err(err)?;
    for (note, since) in Fetched::shared_wanted(store, origin, &shared).map_err(err)? {
        fetched.add_shared(&server.get_ok(&format!("/v1/sync/notes/{note}?since={since}")).await?).map_err(err)?;
    }
    fetched.set_shared(shared);
    Ok(fetched)
}

/// Gets one attachment in parts. Some(true) after the download, Some(false) for an attachment
/// over the limit, None if the server does not have it.
async fn get_attachment(server: &Server<'_>, store: &Mutex<Store>, origin: &str, note: ItemId, hash: &str, limit: u64) -> Result<Option<bool>, JsValue> {
    let head = server.call("GET", &format!("/v1/sync/attachments/{hash}?note={note}&length=0"), None).await?;
    if head.status != 200 {
        return Ok(None);
    }
    if head.total > limit {
        return Ok(Some(false));
    }
    let mut bytes = Vec::with_capacity(head.total as usize);
    while (bytes.len() as u64) < head.total {
        let path = format!("/v1/sync/attachments/{hash}?note={note}&offset={}&length={PART}", bytes.len());
        let a = server.call("GET", &path, None).await?;
        if a.status != 200 || a.body.is_empty() {
            return Err(err(proto::server_error(a.status, &a.body)));
        }
        bytes.extend_from_slice(&a.body);
    }
    proto::attachment_got(store, origin, hash, &bytes).map_err(err)?;
    Ok(Some(true))
}

fn ids(list: &[ItemId]) -> Array {
    list.iter().map(|i| JsValue::from(i.to_string())).collect()
}

/// One sync: sends the changes of this device, gets the changes of the server, and gets the
/// attachments of the changed notes up to 16 MB each. `origin` is the address of the server,
/// which names it in the store. `progress(step, done, of)` runs before each note, with the step
/// send or get. Gives what the sync did. After it, the worker writes the new attachments
/// (`take_staged`).
#[wasm_bindgen]
pub async fn sync(origin: String, request: Function, read: Function, progress: Function) -> Result<Object, JsValue> {
    let store = store()?;
    let server = Server { request: &request, read: Some(&read), progress: Some(&progress) };
    let mut report = Report::default();
    push(&server, &store, &origin, &mut report).await?;
    let fetched = fetch(&server, &store, &origin).await?;
    report.usage = fetched.usage.or(report.usage);
    report.changed = proto::apply(&store, &origin, fetched).map_err(err)?;
    for (note, hash) in proto::attachments_wanted(&store, &report.changed, false).map_err(err)? {
        match get_attachment(&server, &store, &origin, note, &hash, FETCH_AT_ONCE).await? {
            Some(true) => report.attachments_got += 1,
            Some(false) => report.attachments_missing.push((note, hash)),
            None => {}
        }
    }
    let out = Object::new();
    let set = |key: &str, value: JsValue| Reflect::set(&out, &key.into(), &value).map(|_| ());
    set("sent", (report.sent as u32).into())?;
    set("changed", ids(&report.changed).into())?;
    set("refused", ids(&report.refused).into())?;
    set("waiting", report.waiting.iter().map(|w| JsValue::from(w.as_str())).collect::<Array>().into())?;
    set("attachmentsSent", (report.attachments_sent as u32).into())?;
    set("attachmentsGot", (report.attachments_got as u32).into())?;
    set("attachmentsMissing", report.attachments_missing.iter().map(|(n, h)| JsValue::from(Array::of2(&n.to_string().into(), &h.as_str().into()))).collect::<Array>().into())?;
    set("full", report.full.into())?;
    if let Some(u) = report.usage {
        let usage = Object::new();
        Reflect::set(&usage, &"used".into(), &(u.used as f64).into())?;
        Reflect::set(&usage, &"limit".into(), &(u.limit as f64).into())?;
        Reflect::set(&usage, &"room".into(), &(u.room as f64).into())?;
        Reflect::set(&usage, &"near".into(), &u.near().into())?;
        set("usage", usage.into())?;
    }
    Ok(out)
}

/// Gets one attachment of a note, of any size: for a large one when the user opens its note.
/// False if the server does not have it.
#[wasm_bindgen]
pub async fn sync_attachment(origin: String, note: String, hash: String, request: Function) -> Result<bool, JsValue> {
    let store = store()?;
    // No `Function::new`: the policy of the page allows no code from text (no unsafe-eval).
    let server = Server { request: &request, read: None, progress: None };
    let note: ItemId = note.parse().map_err(|_| err("not an item id"))?;
    Ok(get_attachment(&server, &store, &origin, note, &hash, u64::MAX).await? == Some(true))
}

/// True if the store has changes that the server does not have: notes that are at risk until
/// the next sync (ADR-034).
#[wasm_bindgen]
pub fn sync_pending(origin: &str) -> Result<bool, JsValue> {
    let store = store()?;
    let plan = proto::push_plan(&store, origin).map_err(err)?;
    Ok(!plan.notes.is_empty())
}

/// The device signs out: the store forgets the server. With `remove_notes` it loses each note.
#[wasm_bindgen]
pub fn sync_signed_out(origin: &str, remove_notes: bool) -> Result<(), JsValue> {
    let store = store()?;
    proto::signed_out(&store, origin, remove_notes).map_err(err)
}

/// The text of a version as Markdown: the text of the note, then its items as a list.
/// `bytes` is the answer of `GET /v1/sync/notes/NOTE/versions/SEQ`.
#[wasm_bindgen]
pub fn version_markdown(bytes: &[u8]) -> Result<String, JsValue> {
    Ok(chaoz_core::NoteContent::decode(bytes, proto::MAX_ANSWER as usize).map_err(err)?.markdown())
}

/// The note now as Markdown, as `version_markdown` gives a version.
#[wasm_bindgen]
pub fn note_markdown(note: &str) -> Result<String, JsValue> {
    let note: ItemId = note.parse().map_err(|_| err("not an item id"))?;
    let store = store()?;
    let s = store.lock().unwrap_or_else(|e| e.into_inner());
    Ok(s.note_content(note).map_err(err)?.markdown())
}

/// The lines of two texts: each as [kind, text], with the kind same, added (only in `new`), or
/// removed (only in `old`).
#[wasm_bindgen]
pub fn diff(old: &str, new: &str) -> Array {
    chaoz_core::diff_lines(old, new)
        .into_iter()
        .map(|l| {
            let (kind, text) = match l {
                chaoz_core::DiffLine::Same(t) => ("same", t),
                chaoz_core::DiffLine::Added(t) => ("added", t),
                chaoz_core::DiffLine::Removed(t) => ("removed", t),
            };
            JsValue::from(Array::of2(&kind.into(), &text.into()))
        })
        .collect()
}

/// Makes the note equal to a version with new changes, which the next sync sends.
#[wasm_bindgen]
pub fn restore_version(bytes: &[u8]) -> Result<(), JsValue> {
    let content = chaoz_core::NoteContent::decode(bytes, proto::MAX_ANSWER as usize).map_err(err)?;
    let store = store()?;
    let mut s = store.lock().unwrap_or_else(|e| e.into_inner());
    s.restore_note(&content).map(|_| ()).map_err(err)
}

/// The user left a note that a different user shares: the store drops its copy.
#[wasm_bindgen]
pub fn sync_left(origin: &str, note: &str) -> Result<(), JsValue> {
    let note: ItemId = note.parse().map_err(|_| err("not an item id"))?;
    let store = store()?;
    let mut s = store.lock().unwrap_or_else(|e| e.into_inner());
    s.drop_note(note).map_err(err)?;
    s.remove_peer(&proto::shared_peer(origin, note)).map_err(err)
}

/// The attachments of a note that the store does not have: their hashes. The images of an inbox
/// note of nyx24 are in the list only with `captures`: the user asked for them (F127).
#[wasm_bindgen]
pub fn missing_attachments(note: &str, captures: bool) -> Result<Array, JsValue> {
    let note: ItemId = note.parse().map_err(|_| err("not an item id"))?;
    let store = store()?;
    Ok(proto::attachments_wanted(&store, &[note], captures).map_err(err)?.into_iter().map(|(_, h)| JsValue::from(h)).collect())
}
