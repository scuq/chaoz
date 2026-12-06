//! Attachments of notes (F032): images and files that the user pastes or drops.
//!
//! - The core keeps each attachment once, as a file named by the SHA-256 of its bytes, in the
//!   directory `<store file>.files/` next to the store.
//! - The text refers to an attachment with the address `att:<hash>`, as a Markdown image
//!   `![name](att:<hash>)` or link `[name](att:<hash>)`. So the reference syncs with the text,
//!   and the attachments of a note are the addresses in the texts of its items.
//! - The bytes sync apart from the batches (see the sync client), because they can be large.

use crate::{Error, ItemId, Result, Store};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The scheme of the address of an attachment in a text.
pub const ATTACHMENT_SCHEME: &str = "att:";

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS attachments(hash TEXT PRIMARY KEY, size INTEGER NOT NULL, mime TEXT NOT NULL, created INTEGER NOT NULL) WITHOUT ROWID;
";

/// One attachment that the store has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    /// The SHA-256 of the bytes, as 64 lowercase hexadecimal characters.
    pub hash: String,
    pub size: u64,
    /// The media type from the first bytes, for example `image/png`.
    pub mime: String,
}

/// The media type of the bytes, from their first bytes. `application/octet-stream` if unknown.
pub fn sniff_mime(b: &[u8]) -> &'static str {
    match b {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        [_, _, _, _, b'f', b't', b'y', b'p', b'h', b'e', b'i', b'c', ..] => "image/heic",
        [b'%', b'P', b'D', b'F', ..] => "application/pdf",
        _ if std::str::from_utf8(&b[..b.len().min(4096)]).is_ok() && !b.is_empty() => "text/plain",
        _ => "application/octet-stream",
    }
}

/// The hash of each attachment address in a text, in the order of the text, each once.
pub fn attachment_refs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("](att:") {
        let after = &rest[at + 6..];
        let hash: String = after.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        if hash.len() == 64 && after[64..].starts_with(')') && !out.contains(&hash.to_ascii_lowercase()) {
            out.push(hash.to_ascii_lowercase());
        }
        rest = after;
    }
    out
}

/// True if the text is a valid hash of an attachment.
pub fn valid_attachment_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Store {
    /// The directory of the attachments of this store.
    pub fn attachment_dir(&self) -> PathBuf {
        let mut p = self.path.clone().into_os_string();
        p.push(".files");
        PathBuf::from(p)
    }

    /// The file of an attachment, if the store has it.
    pub fn attachment_path(&self, hash: &str) -> Option<PathBuf> {
        if !valid_attachment_hash(hash) {
            return None;
        }
        let p = self.attachment_dir().join(&hash[..2]).join(hash);
        p.exists().then_some(p)
    }

    /// Keeps the bytes as an attachment and gives it. The same bytes give the same attachment.
    pub fn put_attachment(&mut self, bytes: &[u8]) -> Result<Attachment> {
        let hash = hex(&Sha256::digest(bytes));
        let mime = sniff_mime(bytes).to_string();
        let dir = self.attachment_dir().join(&hash[..2]);
        let path = dir.join(&hash);
        if !path.exists() {
            std::fs::create_dir_all(&dir).map_err(io)?;
            let tmp = dir.join(format!("{hash}.tmp"));
            std::fs::write(&tmp, bytes).map_err(io)?;
            std::fs::rename(&tmp, &path).map_err(io)?;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        self.db
            .prepare_cached("INSERT OR IGNORE INTO attachments(hash, size, mime, created) VALUES(?1, ?2, ?3, ?4)")?
            .execute(params![hash, bytes.len() as i64, mime, now])?;
        Ok(Attachment { hash, size: bytes.len() as u64, mime })
    }

    /// Keeps the bytes of an attachment that came from a server. Bytes with a different hash give
    /// an error and change nothing.
    pub fn put_attachment_checked(&mut self, hash: &str, bytes: &[u8]) -> Result<Attachment> {
        if hex(&Sha256::digest(bytes)) != hash {
            return Err(Error::Wire("the bytes of an attachment do not have its hash"));
        }
        self.put_attachment(bytes)
    }

    /// The attachment with this hash, if the store has its bytes.
    pub fn attachment(&self, hash: &str) -> Result<Option<Attachment>> {
        if self.attachment_path(hash).is_none() {
            return Ok(None);
        }
        Ok(self
            .db
            .prepare_cached("SELECT size, mime FROM attachments WHERE hash=?1")?
            .query_row([hash], |r| Ok(Attachment { hash: hash.to_string(), size: r.get::<_, i64>(0)? as u64, mime: r.get(1)? }))
            .optional()?)
    }

    /// The hashes of the attachments that the texts of a note and its items refer to.
    pub fn attachments_of(&self, note: ItemId) -> Result<Vec<String>> {
        let mut out = BTreeSet::new();
        out.extend(attachment_refs(&self.get(note)?.text));
        for (_, _, text, _) in self.subtree(note)? {
            out.extend(attachment_refs(&text));
        }
        Ok(out.into_iter().collect())
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn io(e: std::io::Error) -> Error {
    Error::Text(format!("attachment file: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_names_its_attachments() {
        let h = "ab".repeat(32);
        let text = format!("A ![shot.png](att:{h}) and [doc](att:{}) and [x](att:{h}) and [bad](att:123)", "CD".repeat(32));
        assert_eq!(attachment_refs(&text), vec![h, "cd".repeat(32)]);
        assert_eq!(sniff_mime(&[0x89, b'P', b'N', b'G', 1]), "image/png");
        assert_eq!(sniff_mime(&[0, 159, 146, 150]), "application/octet-stream");
    }
}
