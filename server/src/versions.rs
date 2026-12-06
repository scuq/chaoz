//! The history of a note (F034, ADR-029). The versions are in the store of the owner of the note
//! (ADR-031). The core keeps them: this module decides when, and gives the routes.
//!
//! - Before each merge, the run of edits of the note ends if a different author, or an agent,
//!   sends the batch, or if the run had no edit for the pause. The note becomes a version.
//! - A batch of an agent has a version before and after it. An agent is a connection with a
//!   scope other than the account of a device.
//! - The history shows the versions, the newest first. Before it shows, a run with no edit for
//!   the pause ends. Save Version ends the run at once.
//! - A restore is the work of the device: it gets the content of a version and makes new changes.

use crate::app::AppState;
use crate::oauth::{Bearer, SCOPE_ACCOUNT, bearer};
use crate::store::now_ms;
use crate::sync::{Refusal, blocking, can_write, lock, parse_note, readable, refuse};
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chaoz_core::{Author, ItemId};
use serde_json::json;

/// The content type of the content of a version in the binary form of the core.
pub const VERSION_TYPE: &str = "application/vnd.chaoz.version";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/sync/notes/{id}/versions", get(list).post(save))
        .route("/v1/sync/notes/{id}/versions/{seq}", get(content))
}

/// The author of the changes of a connection, as the history shows it.
pub fn author(b: &Bearer) -> Author {
    if b.grant.scope == SCOPE_ACCOUNT {
        Author { id: b.grant.id.clone(), name: format!("{} on {}", b.user.name, b.grant.name), agent: false }
    } else {
        Author { id: b.grant.id.clone(), name: b.grant.name.clone(), agent: true }
    }
}

/// The time of the pause and of the versions that all stay, in milliseconds.
fn times(state: &AppState) -> (u64, u64) {
    let l = &state.config.limits;
    (l.version_pause_seconds * 1000, l.version_days * 24 * 3600 * 1000)
}

/// Before a merge: the run of edits of each note ends as `before_edit` of the core says.
pub fn before_merge(state: &AppState, s: &mut chaoz_core::Store, notes: &[ItemId], author: &Author) -> chaoz_core::Result<()> {
    let (pause, _) = times(state);
    let now = now_ms() as u64;
    for n in notes {
        s.before_edit(*n, author, now, pause)?;
    }
    Ok(())
}

/// After a merge: the run of edits goes on, or the change of an agent becomes a version. Then
/// the old versions of each note go.
pub fn after_merge(state: &AppState, s: &mut chaoz_core::Store, notes: &[ItemId], author: &Author) -> chaoz_core::Result<()> {
    let (_, keep) = times(state);
    let now = now_ms() as u64;
    for n in notes {
        if s.get(*n).is_ok() {
            s.edited(*n, author, now)?;
            s.prune_versions(*n, now, keep)?;
        }
    }
    Ok(())
}

/// The owner of a note that the user can read, else a refusal as for a note that does not exist.
fn owner_of(state: &AppState, b: &Bearer, note: ItemId) -> std::result::Result<String, Refusal> {
    readable(state, &b.user, note)?;
    Ok(state.store.note_owner(note)?.unwrap_or_default())
}

/// The versions of a note, the newest first.
async fn list(State(state): State<AppState>, headers: HeaderMap, UrlPath(id): UrlPath<String>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = blocking(move || {
        let note = parse_note(&id)?;
        let owner = owner_of(&state, &b, note)?;
        let store = state.stores.get(&owner)?;
        let mut s = lock(&store);
        let (pause, keep) = times(&state);
        let now = now_ms() as u64;
        if s.get(note).is_ok() {
            s.end_run(note, now, Some(pause))?;
            s.prune_versions(note, now, keep)?;
        }
        let v: Vec<_> = s
            .versions(note)?
            .into_iter()
            .map(|v| json!({ "seq": v.seq, "at_ms": v.at_ms, "author": v.author.name, "agent": v.author.agent, "summary": v.summary }))
            .collect();
        Ok(json!({ "versions": v }))
    })
    .await;
    match result {
        Ok(v) => Json(v).into_response(),
        Err(r) => r.into_response(),
    }
}

/// Save Version: the note as it is now becomes a version. A user who can only read the note
/// cannot save a version.
async fn save(State(state): State<AppState>, headers: HeaderMap, UrlPath(id): UrlPath<String>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = blocking(move || {
        let note = parse_note(&id)?;
        let owner = owner_of(&state, &b, note)?;
        if !can_write(&state, &b.user.id, note, &owner)? {
            return Err(refuse(StatusCode::FORBIDDEN, "no_right", "the user cannot write the note"));
        }
        let store = state.stores.get(&owner)?;
        let mut s = lock(&store);
        if s.get(note).is_err() {
            return Err(refuse(StatusCode::NOT_FOUND, "no_note", "no such note"));
        }
        let now = now_ms() as u64;
        let seq = match s.end_run(note, now, None)? {
            Some(seq) => Some(seq),
            None => s.save_version(note, &author(&b), now)?,
        };
        let last = s.versions(note)?.first().map(|v| v.seq);
        Ok(json!({ "seq": seq.or(last), "new": seq.is_some() }))
    })
    .await;
    match result {
        Ok(v) => Json(v).into_response(),
        Err(r) => r.into_response(),
    }
}

/// The content of one version, in the binary form of the core.
async fn content(State(state): State<AppState>, headers: HeaderMap, UrlPath((id, seq)): UrlPath<(String, u64)>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = blocking(move || {
        let note = parse_note(&id)?;
        let owner = owner_of(&state, &b, note)?;
        let store = state.stores.get(&owner)?;
        let s = lock(&store);
        s.version_content(note, seq)?.map(|c| c.encode()).ok_or_else(|| refuse(StatusCode::NOT_FOUND, "no_version", "no such version"))
    })
    .await;
    match result {
        Ok(bytes) => {
            let mut res = bytes.into_response();
            res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(VERSION_TYPE));
            res
        }
        Err(r) => r.into_response(),
    }
}
