//! Shares of notes (F033, ADR-029): the owner of a note gives other users of the server the role
//! read or write. The note stays in the store of its owner (ADR-031).
//!
//! - The central database has one row for each member of a note, with the role.
//! - The sync routes give the batches of a member to the store of the owner, and check the role
//!   at each read and each write. The end of a share stops the sync of the note for the member
//!   at once: the next request of the member gets a refusal.
//! - The owner adds a member by the name of the account, changes a role, and removes a member.
//!   A member can leave. Only the owner moves a shared note to the trash.
//! - The live channel tells a member of each change of a share and of each change of the note.

use crate::app::AppState;
use crate::oauth::bearer;
use crate::store::{Store, now_ms};
use crate::sync::{Changed, Refusal, blocking, lock, parse_note, refuse};
use crate::Result;
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};
use chaoz_core::ItemId;
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS shares (
    note BLOB NOT NULL,
    member TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    PRIMARY KEY (note, member)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS shares_member ON shares (member);
";

/// The role of a member of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Read,
    Write,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Read => "read",
            Role::Write => "write",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "read" => Some(Role::Read),
            "write" => Some(Role::Write),
            _ => None,
        }
    }
}

/// A note that a different user shares with the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedNote {
    pub note: ItemId,
    pub owner_id: String,
    pub owner_name: String,
    pub role: Role,
}

impl Store {
    /// The role of a member of a note, or None if the user is not a member.
    pub fn share_role(&self, note: ItemId, member_id: &str) -> Result<Option<Role>> {
        let role: Option<String> =
            self.db().query_row("SELECT role FROM shares WHERE note = ?1 AND member = ?2", params![note, member_id], |r| r.get(0)).optional()?;
        Ok(role.as_deref().and_then(Role::parse))
    }

    /// Adds a member to a note, or changes the role of a member.
    pub fn set_share(&self, note: ItemId, member_id: &str, role: Role) -> Result<()> {
        self.db().execute(
            "INSERT INTO shares (note, member, role, created_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(note, member) DO UPDATE SET role = ?3",
            params![note, member_id, role.as_str(), now_ms()],
        )?;
        Ok(())
    }

    /// Removes a member from a note. False if the user was not a member.
    pub fn remove_share(&self, note: ItemId, member_id: &str) -> Result<bool> {
        Ok(self.db().execute("DELETE FROM shares WHERE note = ?1 AND member = ?2", params![note, member_id])? > 0)
    }

    /// The members of a note with their names and roles, sorted by name.
    pub fn members(&self, note: ItemId) -> Result<Vec<(String, String, Role)>> {
        let db = self.db();
        let mut q = db.prepare("SELECT u.id, u.name, s.role FROM shares s JOIN users u ON u.id = s.member WHERE s.note = ?1 ORDER BY u.name")?;
        let v = q
            .query_map([note], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v.into_iter().filter_map(|(id, name, role)| Role::parse(&role).map(|r| (id, name, r))).collect())
    }

    /// The notes that other users share with the user.
    pub fn shared_with(&self, member_id: &str) -> Result<Vec<SharedNote>> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT s.note, n.owner, u.name, s.role FROM shares s JOIN notes n ON n.id = s.note JOIN users u ON u.id = n.owner
             WHERE s.member = ?1 ORDER BY s.note",
        )?;
        let v = q
            .query_map([member_id], |r| Ok((r.get::<_, ItemId>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v.into_iter()
            .filter_map(|(note, owner_id, owner_name, role)| Role::parse(&role).map(|role| SharedNote { note, owner_id, owner_name, role }))
            .collect())
    }

    /// The notes of the user that have members, with the number of members.
    pub fn shared_by(&self, owner_id: &str) -> Result<Vec<(ItemId, u64)>> {
        let db = self.db();
        let mut q = db.prepare(
            "SELECT s.note, count(*) FROM shares s JOIN notes n ON n.id = s.note WHERE n.owner = ?1 GROUP BY s.note ORDER BY s.note",
        )?;
        let v = q.query_map([owner_id], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// The ids of the members of a note.
    pub fn member_ids(&self, note: ItemId) -> Result<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare("SELECT member FROM shares WHERE note = ?1")?;
        let v = q.query_map([note], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Removes the shares of the notes of an owner, for the deletion of the account.
    pub(crate) fn delete_shares_of_owner(&self, owner_id: &str) -> Result<()> {
        self.db().execute("DELETE FROM shares WHERE note IN (SELECT id FROM notes WHERE owner = ?1)", [owner_id])?;
        Ok(())
    }
}

/// Tells each member and the owner of a note that it changed, except the connection that sent
/// the change. `by` is the name of the AI agent that changed it.
pub fn tell(state: &AppState, owner_id: &str, note: ItemId, grant_id: &str, version: u64, by: Option<&str>) {
    let mut users = state.store.member_ids(note).unwrap_or_default();
    users.push(owner_id.to_string());
    for user_id in users {
        let _ = state.hub.send(Changed { user_id, grant_id: grant_id.to_string(), note: Some(note), version, by: by.map(str::to_string) });
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/v1/shares/{id}", get(info))
        .route("/v1/shares/{id}/members/{name}", put(add).delete(remove))
        .route("/v1/sync/shared", get(shared))
}

fn owner_or_404(state: &AppState, note: ItemId) -> std::result::Result<String, Refusal> {
    state.store.note_owner(note)?.ok_or_else(|| refuse(StatusCode::NOT_FOUND, "no_note", "no such note"))
}

/// The owner and the members of a note, for the owner and for each member.
async fn info(State(state): State<AppState>, headers: HeaderMap, UrlPath(id): UrlPath<String>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = blocking(move || {
        let note = parse_note(&id)?;
        let owner = owner_or_404(&state, note)?;
        let role = if owner == b.user.id {
            "owner"
        } else {
            match state.store.share_role(note, &b.user.id)? {
                Some(r) => r.as_str(),
                None => return Err(refuse(StatusCode::NOT_FOUND, "no_note", "no such note")),
            }
        };
        let owner_name = state.store.user(&owner)?.map(|u| u.name).unwrap_or_default();
        let members: Vec<_> = state.store.members(note)?.into_iter().map(|(_, name, r)| json!({ "name": name, "role": r.as_str() })).collect();
        Ok(json!({ "owner": owner_name, "role": role, "members": members }))
    })
    .await;
    match result {
        Ok(v) => Json(v).into_response(),
        Err(r) => r.into_response(),
    }
}

#[derive(Deserialize)]
struct RoleBody {
    role: String,
}

/// Adds a member or changes the role of a member. Only the owner.
async fn add(State(state): State<AppState>, headers: HeaderMap, UrlPath((id, name)): UrlPath<(String, String)>, Json(body): Json<RoleBody>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let st = state.clone();
    let result = blocking(move || {
        let note = parse_note(&id)?;
        let owner = owner_or_404(&st, note)?;
        if owner != b.user.id {
            return Err(if st.store.share_role(note, &b.user.id)?.is_some() {
                refuse(StatusCode::FORBIDDEN, "owner_only", "only the owner shares the note")
            } else {
                refuse(StatusCode::NOT_FOUND, "no_note", "no such note")
            });
        }
        let role = Role::parse(&body.role).ok_or_else(|| refuse(StatusCode::BAD_REQUEST, "invalid", "the role is read or write"))?;
        let member = st.store.user_named(&name)?.ok_or_else(|| refuse(StatusCode::NOT_FOUND, "no_user", "no account has this name"))?;
        if member.id == owner {
            return Err(refuse(StatusCode::BAD_REQUEST, "invalid", "the owner is not a member"));
        }
        st.store.set_share(note, &member.id, role)?;
        let _ = st.store.audit(&b.user.name, "", "share", &format!("{note} {} {}", member.name, role.as_str()));
        let _ = st.hub.send(Changed { user_id: member.id, grant_id: b.grant.id.clone(), note: Some(note), version: 0, by: None });
        Ok(json!({ "name": member.name, "role": role.as_str() }))
    })
    .await;
    match result {
        Ok(v) => Json(v).into_response(),
        Err(r) => r.into_response(),
    }
}

/// Removes a member: the owner removes any member, a member removes only itself (leave).
async fn remove(State(state): State<AppState>, headers: HeaderMap, UrlPath((id, name)): UrlPath<(String, String)>) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let st = state.clone();
    let result = blocking(move || {
        let note = parse_note(&id)?;
        let owner = owner_or_404(&st, note)?;
        let leave = name == b.user.name;
        if owner != b.user.id && !(leave && st.store.share_role(note, &b.user.id)?.is_some()) {
            return Err(if st.store.share_role(note, &b.user.id)?.is_some() {
                refuse(StatusCode::FORBIDDEN, "owner_only", "only the owner removes a different member")
            } else {
                refuse(StatusCode::NOT_FOUND, "no_note", "no such note")
            });
        }
        let member = st.store.user_named(&name)?.ok_or_else(|| refuse(StatusCode::NOT_FOUND, "no_user", "no account has this name"))?;
        if !st.store.remove_share(note, &member.id)? {
            return Err(refuse(StatusCode::NOT_FOUND, "no_member", "the user is not a member of the note"));
        }
        let _ = st.store.audit(&b.user.name, "", if leave { "share_left" } else { "share_removed" }, &format!("{note} {}", member.name));
        let _ = st.hub.send(Changed { user_id: member.id, grant_id: b.grant.id.clone(), note: Some(note), version: 0, by: None });
        Ok(json!({ "removed": member.name }))
    })
    .await;
    match result {
        Ok(v) => Json(v).into_response(),
        Err(r) => r.into_response(),
    }
}

/// The notes that other users share with the user, with the role and the version of the store
/// of the owner, and the notes of the user that have members.
async fn shared(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let b = match bearer(&state, &headers) {
        Ok(b) => b,
        Err(res) => return res,
    };
    let result = blocking(move || {
        let mut with_me = Vec::new();
        for s in state.store.shared_with(&b.user.id)? {
            let store = state.stores.get(&s.owner_id)?;
            let version = lock(&store).version()?;
            with_me.push(json!({ "note": s.note.to_string(), "owner": s.owner_name, "role": s.role.as_str(), "version": version }));
        }
        let by_me: Vec<_> = state.store.shared_by(&b.user.id)?.into_iter().map(|(n, count)| json!({ "note": n.to_string(), "members": count })).collect();
        Ok(json!({ "with_me": with_me, "by_me": by_me }))
    })
    .await;
    match result {
        Ok(v) => Json(v).into_response(),
        Err(r) => r.into_response(),
    }
}
