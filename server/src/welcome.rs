//! The welcome notes of a new account (F062, ADR-039): a text note, an outline, and how to
//! connect ChatGPT or Claude. The server makes them one time, when a sign-up makes the account.
//! The devices get them with the first sync. The texts are in `server/welcome/`.
//!
//! A failure does not stop the sign-up: the caller writes it to the audit log.

use crate::accounts::User;
use crate::app::AppState;
use chaoz_core::{Author, ItemId, Position, parse_outline};

const WELCOME: &str = include_str!("../welcome/welcome.md");
/// The first line is the title. The other lines are the items.
const OUTLINE: &str = include_str!("../welcome/outline.md");
const CONNECT: &str = include_str!("../welcome/connect.md");

/// The author of the versions of the welcome notes.
fn author() -> Author {
    Author { id: "server:welcome".into(), name: "chaoz".into(), agent: false }
}

/// The text of the outline note and its item lines.
fn outline_parts() -> (&'static str, &'static str) {
    OUTLINE.split_once('\n').unwrap_or((OUTLINE, ""))
}

/// Makes the welcome notes in the store of the account. Gives the number of notes. The newest
/// note is the welcome note, so that the list shows it first.
pub fn make(state: &AppState, user: &User) -> Result<usize, String> {
    let limits = &state.config.limits;
    let count = state.store.note_count(&user.id).map_err(|e| e.to_string())?;
    if count + 3 > limits.notes_per_account {
        return Err(format!("the account has room for {} notes", limits.notes_per_account.saturating_sub(count)));
    }
    let (title, items) = outline_parts();
    let size = WELCOME.len() + OUTLINE.len() + CONNECT.len();
    crate::sync::check_room(state, &user.id, size as u64).map_err(|r| r.reason)?;
    let store = state.stores.get(&user.id).map_err(|e| e.to_string())?;
    let mut s = store.lock().unwrap_or_else(|e| e.into_inner());
    let lines = parse_outline(items);
    let mut made = Vec::new();
    for (text, outline) in [(CONNECT, &[][..]), (title, &lines[..]), (WELCOME, &[][..])] {
        let id = s
            .batch(|s| {
                let id = s.create(Position::LastIn(ItemId::ROOT), text.trim_end())?;
                s.add_outline(id, None, outline)?;
                Ok(id)
            })
            .map_err(|e| e.to_string())?;
        made.push(id);
    }
    if !state.store.claim_notes(&user.id, &made).map_err(|e| e.to_string())? {
        return Err("a note id is taken".into());
    }
    crate::versions::after_merge(state, &mut s, &made, &author()).map_err(|e| e.to_string())?;
    Ok(made.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chaoz_core::State;

    /// The texts of the welcome notes: the outline has more than one level and both task states,
    /// and the text notes have a title line.
    #[test]
    fn the_welcome_texts_are_good() {
        let (title, items) = outline_parts();
        assert!(!title.starts_with('-') && title.contains("#welcome"));
        let lines = parse_outline(items);
        assert!(lines.len() > 10);
        assert!(lines.iter().any(|l| l.depth == 1) && lines.iter().all(|l| l.depth <= 1));
        assert!(lines.iter().any(|l| l.state == State::Open) && lines.iter().any(|l| l.state == State::Done));
        for t in [WELCOME, CONNECT] {
            assert!(t.starts_with("# ") && t.trim_end().ends_with("#welcome"));
        }
    }
}
