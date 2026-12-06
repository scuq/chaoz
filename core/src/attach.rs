//! Attachments of notes (F032): images and files that the user pastes or drops.
//!
//! - The core keeps each attachment once, as a file named by the SHA-256 of its bytes, in the
//!   directory `<store file>.files/` next to the store.
//! - The text refers to an attachment with the address `att:<hash>`, as a Markdown image
//!   `![name](att:<hash>)` or link `[name](att:<hash>)`. So the reference syncs with the text,
//!   and the attachments of a note are the addresses in the texts of its items.
//! - The bytes sync apart from the batches (see the sync client), because they can be large.
//! - The store does its file work through `AttachmentFiles`. The default keeps the files in the
//!   directory. A browser has no file system for the core, so the web client gives its own
//!   (F051).

use crate::{Error, ItemId, Result, Store};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Where a store keeps the bytes of its attachments, by their hash. Each hash is valid: the store
/// checks it before a call.
pub trait AttachmentFiles: Send {
    /// True if the bytes of this attachment are there.
    fn has(&self, hash: &str) -> bool;
    /// Keeps the bytes. After an error or a stop of the process, `has` must not be true for a
    /// part of the bytes.
    fn write(&self, hash: &str, bytes: &[u8]) -> Result<()>;
    /// The bytes, or None if they are not there.
    fn read(&self, hash: &str) -> Result<Option<Vec<u8>>>;
    /// The file with the bytes, if this is a directory of a file system and the file is there.
    fn path(&self, _hash: &str) -> Option<PathBuf> {
        None
    }
}

/// The attachments as files in a directory of the file system: `<dir>/<first two characters>/<hash>`.
pub struct DirectoryFiles {
    dir: PathBuf,
}

impl DirectoryFiles {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        DirectoryFiles { dir: dir.into() }
    }

    fn file(&self, hash: &str) -> PathBuf {
        self.dir.join(&hash[..2]).join(hash)
    }
}

impl AttachmentFiles for DirectoryFiles {
    fn has(&self, hash: &str) -> bool {
        self.file(hash).exists()
    }

    fn write(&self, hash: &str, bytes: &[u8]) -> Result<()> {
        let path = self.file(hash);
        let dir = self.dir.join(&hash[..2]);
        std::fs::create_dir_all(&dir).map_err(io)?;
        // A new name first: a stop of the process leaves no file with a part of the bytes.
        let tmp = dir.join(format!("{hash}.tmp"));
        std::fs::write(&tmp, bytes).map_err(io)?;
        std::fs::rename(&tmp, &path).map_err(io)
    }

    fn read(&self, hash: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.file(hash)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(io(e)),
        }
    }

    fn path(&self, hash: &str) -> Option<PathBuf> {
        let p = self.file(hash);
        p.exists().then_some(p)
    }
}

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

    /// The file of an attachment, if the store has it and keeps its attachments in a directory.
    pub fn attachment_path(&self, hash: &str) -> Option<PathBuf> {
        if !valid_attachment_hash(hash) {
            return None;
        }
        self.files.path(hash)
    }

    /// The bytes of an attachment, if the store has them.
    pub fn attachment_bytes(&self, hash: &str) -> Result<Option<Vec<u8>>> {
        if !valid_attachment_hash(hash) {
            return Ok(None);
        }
        self.files.read(hash)
    }

    /// Keeps the bytes as an attachment and gives it. The same bytes give the same attachment.
    pub fn put_attachment(&mut self, bytes: &[u8]) -> Result<Attachment> {
        let hash = hex(&Sha256::digest(bytes));
        let mime = sniff_mime(bytes).to_string();
        if !self.files.has(&hash) {
            self.files.write(&hash, bytes)?;
        }
        // The clock of the store: a browser has no system clock for the core.
        let now = self.hlc.wall_now() as i64;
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
        if !valid_attachment_hash(hash) || !self.files.has(hash) {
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

    /// Attachments in memory, as a store with no file system has them.
    #[derive(Default, Clone)]
    struct Memory(std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>>);

    impl AttachmentFiles for Memory {
        fn has(&self, hash: &str) -> bool {
            self.0.lock().unwrap().contains_key(hash)
        }
        fn write(&self, hash: &str, bytes: &[u8]) -> Result<()> {
            self.0.lock().unwrap().insert(hash.to_string(), bytes.to_vec());
            Ok(())
        }
        fn read(&self, hash: &str) -> Result<Option<Vec<u8>>> {
            Ok(self.0.lock().unwrap().get(hash).cloned())
        }
    }

    #[test]
    fn a_store_keeps_its_attachments_where_the_caller_says() {
        let dir = tempfile::tempdir().unwrap();
        let memory = Memory::default();
        let opts = crate::Options { attachment_files: Some(Box::new(memory.clone())), clock: Some(Box::new(|| 1_234)), ..Default::default() };
        let mut s = Store::open_with(dir.path().join("s.db"), opts).unwrap();
        let png = [0x89, b'P', b'N', b'G', 1, 2, 3];
        let a = s.put_attachment(&png).unwrap();
        assert_eq!((a.size, a.mime.as_str()), (7, "image/png"));
        // The bytes are with the caller and not in the directory, and the store has no path.
        assert_eq!(memory.0.lock().unwrap().get(&a.hash).unwrap(), &png);
        assert!(!s.attachment_dir().exists());
        assert_eq!(s.attachment_path(&a.hash), None);
        assert_eq!(s.attachment(&a.hash).unwrap(), Some(a.clone()));
        assert_eq!(s.attachment_bytes(&a.hash).unwrap().unwrap(), png);
        // The time is that of the clock of the store.
        let created: i64 = s.db.query_row("SELECT created FROM attachments WHERE hash=?1", [&a.hash], |r| r.get(0)).unwrap();
        assert_eq!(created, 1_234);
        // The store has an attachment only with its bytes.
        memory.0.lock().unwrap().clear();
        assert_eq!(s.attachment(&a.hash).unwrap(), None);
        assert_eq!(s.attachment_bytes(&a.hash).unwrap(), None);
        assert_eq!(s.attachment_bytes("not a hash").unwrap(), None);
    }

    #[test]
    fn the_default_keeps_attachments_in_the_directory() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().join("s.db")).unwrap();
        let a = s.put_attachment(b"plain text").unwrap();
        let path = s.attachment_path(&a.hash).unwrap();
        assert_eq!(path, s.attachment_dir().join(&a.hash[..2]).join(&a.hash));
        assert_eq!(std::fs::read(&path).unwrap(), b"plain text");
        assert_eq!(s.attachment_bytes(&a.hash).unwrap().unwrap(), b"plain text");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(s.attachment(&a.hash).unwrap(), None);
    }
}
