//! The connection log (F063, ADR-040): from where and how often each user, device, and AI agent
//! connects, for the administrator. It keeps no content: no note, no tool, no text.
//!
//! - One row for each day, user, kind, source, address, and way of sign-in, with the number of
//!   connects and requests and the first and the last time.
//! - A web sign-in and a live channel are connects; a sync request and an MCP message are
//!   requests; an MCP `initialize` is a connect.
//! - The counts stay in memory and go to the database at most once a minute, and before the
//!   log is read: a sync of many notes does not write once for each note.
//! - `connection_log_days` of the configuration keeps the rows; 0 keeps no log.

use crate::app::AppState;
use crate::store::{Store, now_ms};
use crate::Result;
use rusqlite::params;
use std::collections::HashMap;
use std::net::IpAddr;

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS connections (
    day INTEGER NOT NULL,
    user_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    source TEXT NOT NULL,
    addr TEXT NOT NULL,
    how TEXT NOT NULL,
    name TEXT NOT NULL,
    connects INTEGER NOT NULL,
    requests INTEGER NOT NULL,
    first_ms INTEGER NOT NULL,
    last_ms INTEGER NOT NULL,
    PRIMARY KEY (day, user_id, kind, source, addr, how)) WITHOUT ROWID;";

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// The counts go to the database after this time, or when this many rows wait.
const FLUSH_MS: i64 = 60 * 1000;
const FLUSH_ROWS: usize = 1000;

/// What connects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A browser session of the account pages.
    Web,
    /// A device with a token of the account: an app, the web client, the command-line tool.
    Device,
    /// An AI agent at an MCP endpoint.
    Agent,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Web => "web",
            Kind::Device => "device",
            Kind::Agent => "agent",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    day: i64,
    user_id: String,
    kind: Kind,
    source: String,
    addr: String,
    how: String,
}

#[derive(Clone, Debug)]
struct Counts {
    name: String,
    connects: i64,
    requests: i64,
    first_ms: i64,
    last_ms: i64,
}

/// The counts that wait for the database.
#[derive(Default)]
pub struct Pending {
    rows: HashMap<Key, Counts>,
    flushed_ms: i64,
}

/// One row of the log, for the admin page and the command line.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Connection {
    pub day: i64,
    pub user: String,
    pub kind: String,
    /// The grant of a device, or the endpoint of an agent. Empty for a browser session.
    pub source: String,
    /// The name of the device, the agent, or the way of sign-in.
    pub name: String,
    pub addr: String,
    pub how: String,
    pub connects: i64,
    pub requests: i64,
    pub first_ms: i64,
    pub last_ms: i64,
}

/// One event of a connection.
pub struct Seen<'a> {
    pub user_id: &'a str,
    pub kind: Kind,
    pub source: &'a str,
    /// The name to show. A new name that is not empty replaces the old one of the same row.
    pub name: &'a str,
    pub addr: IpAddr,
    pub how: &'a str,
    pub connect: bool,
}

tokio::task_local! {
    /// The client address of the request that runs: the guard of the router sets it, so that
    /// the check of a token can log the connection.
    pub static CLIENT: IpAddr;
}

/// The client address of the request that runs, if a request runs.
pub fn client() -> Option<IpAddr> {
    CLIENT.try_with(|a| *a).ok()
}

/// Logs one event, if the configuration keeps a log. A failure goes to stderr only.
pub fn seen(state: &AppState, event: Seen<'_>) {
    if state.config.connection_log_days == 0 {
        return;
    }
    if let Err(e) = state.store.connection(&event, now_ms()) {
        eprintln!("chaoz-server: the connection log: {e}");
    }
}

impl Store {
    /// Adds one event to the counts. Writes the counts to the database when they waited long
    /// enough.
    pub fn connection(&self, e: &Seen<'_>, at_ms: i64) -> Result<()> {
        let flush = {
            let mut p = self.pending();
            if p.flushed_ms == 0 {
                p.flushed_ms = at_ms;
            }
            let key = Key { day: at_ms.div_euclid(DAY_MS), user_id: e.user_id.into(), kind: e.kind, source: e.source.into(), addr: e.addr.to_string(), how: e.how.into() };
            let c = p.rows.entry(key).or_insert_with(|| Counts { name: String::new(), connects: 0, requests: 0, first_ms: at_ms, last_ms: at_ms });
            if !e.name.is_empty() {
                c.name = e.name.chars().filter(|c| !c.is_control()).take(80).collect();
            }
            if e.connect {
                c.connects += 1;
            } else {
                c.requests += 1;
            }
            c.last_ms = at_ms;
            at_ms - p.flushed_ms >= FLUSH_MS || p.rows.len() >= FLUSH_ROWS
        };
        if flush { self.flush_connections(at_ms) } else { Ok(()) }
    }

    /// Writes the counts that wait to the database.
    pub fn flush_connections(&self, at_ms: i64) -> Result<()> {
        let rows = {
            let mut p = self.pending();
            p.flushed_ms = at_ms;
            std::mem::take(&mut p.rows)
        };
        if rows.is_empty() {
            return Ok(());
        }
        let mut db = self.db();
        let tx = db.transaction()?;
        {
            let mut st = tx.prepare_cached(
                "INSERT INTO connections (day, user_id, kind, source, addr, how, name, connects, requests, first_ms, last_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT (day, user_id, kind, source, addr, how) DO UPDATE SET
                   name = CASE WHEN excluded.name = '' THEN name ELSE excluded.name END,
                   connects = connects + excluded.connects, requests = requests + excluded.requests,
                   first_ms = min(first_ms, excluded.first_ms), last_ms = max(last_ms, excluded.last_ms)",
            )?;
            for (k, c) in rows {
                st.execute(params![k.day, k.user_id, k.kind.as_str(), k.source, k.addr, k.how, c.name, c.connects, c.requests, c.first_ms, c.last_ms])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// The rows of the last `days` days, the newest day and the last connection first. With a
    /// user name or a kind, only those rows.
    pub fn connections(&self, days: i64, user: Option<&str>, kind: Option<&str>, limit: u32) -> Result<Vec<Connection>> {
        let now = now_ms();
        self.flush_connections(now)?;
        let since = now.div_euclid(DAY_MS) - days.max(1) + 1;
        let db = self.db();
        let mut q = db.prepare(
            "SELECT c.day, coalesce(u.name, c.user_id), c.kind, c.source, c.name, c.addr, c.how, c.connects, c.requests, c.first_ms, c.last_ms
             FROM connections c LEFT JOIN users u ON u.id = c.user_id
             WHERE c.day >= ?1 AND (?2 IS NULL OR u.name = ?2) AND (?3 IS NULL OR c.kind = ?3)
             ORDER BY c.day DESC, c.last_ms DESC LIMIT ?4",
        )?;
        let rows = q.query_map(params![since, user, kind, limit], |r| {
            Ok(Connection {
                day: r.get(0)?,
                user: r.get(1)?,
                kind: r.get(2)?,
                source: r.get(3)?,
                name: r.get(4)?,
                addr: r.get(5)?,
                how: r.get(6)?,
                connects: r.get(7)?,
                requests: r.get(8)?,
                first_ms: r.get(9)?,
                last_ms: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The entries of the audit log with one of the actions since a time, the newest first: the
    /// failed sign-ins and the refused tokens of the admin page.
    pub fn audit_since(&self, actions: &[&str], since_ms: i64, limit: u32) -> Result<Vec<crate::store::AuditEntry>> {
        let db = self.db();
        let list = actions.iter().map(|a| format!("'{}'", a.replace('\'', ""))).collect::<Vec<_>>().join(",");
        let mut q = db.prepare(&format!(
            "SELECT at_ms, actor, addr, action, detail FROM audit WHERE at_ms >= ?1 AND action IN ({list}) ORDER BY id DESC LIMIT ?2"
        ))?;
        let rows = q.query_map(params![since_ms, limit], |r| {
            Ok(crate::store::AuditEntry { at_ms: r.get(0)?, actor: r.get(1)?, addr: r.get(2)?, action: r.get(3)?, detail: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Removes the rows older than `days` days. Gives the number of rows.
    pub fn prune_connections(&self, days: i64, now: i64) -> Result<usize> {
        self.flush_connections(now)?;
        let keep_from = now.div_euclid(DAY_MS) - days + 1;
        let n = if days <= 0 {
            self.db().execute("DELETE FROM connections", [])?
        } else {
            self.db().execute("DELETE FROM connections WHERE day < ?1", [keep_from])?
        };
        Ok(n)
    }
}

/// The date of a day of the log, as YYYY-MM-DD in UTC.
pub fn day_text(day: i64) -> String {
    // Days since 1970-01-01 to a civil date (H. Hinnant).
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_text_gives_the_date() {
        assert_eq!(day_text(0), "1970-01-01");
        assert_eq!(day_text(20_794), "2026-12-07");
        assert_eq!(day_text(11_016), "2000-02-29");
    }
}
