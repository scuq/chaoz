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
    /// Removes the bytes, for a file that expired (F101). A missing file is no error. The default
    /// keeps the bytes.
    fn remove(&self, _hash: &str) -> Result<()> {
        Ok(())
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

    fn remove(&self, hash: &str) -> Result<()> {
        match std::fs::remove_file(self.file(hash)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
            _ => Ok(()),
        }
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
        _ if archive_kind(b).is_some() => archive_kind(b).unwrap_or_default(),
        _ if std::str::from_utf8(&b[..b.len().min(4096)]).is_ok() && !b.is_empty() => "text/plain",
        _ => "application/octet-stream",
    }
}

/// The media type of an archive by its first bytes: zip, tar, or a tar that gzip, bzip2, xz or
/// zstd compressed (F101). None for other bytes.
pub fn archive_kind(b: &[u8]) -> Option<&'static str> {
    match b {
        [b'P', b'K', 3, 4, ..] | [b'P', b'K', 5, 6, ..] => Some("application/zip"),
        [0x1f, 0x8b, ..] => Some("application/gzip"),
        [b'B', b'Z', b'h', ..] => Some("application/x-bzip2"),
        [0xfd, b'7', b'z', b'X', b'Z', 0, ..] => Some("application/x-xz"),
        [0x28, 0xb5, 0x2f, 0xfd, ..] => Some("application/zstd"),
        _ if b.len() >= 263 && &b[257..262] == b"ustar" => Some("application/x-tar"),
        _ => None,
    }
}

/// The file names that each archive kind has, in lowercase.
pub fn archive_names(kind: &str) -> &'static [&'static str] {
    match kind {
        "application/zip" => &[".zip"],
        "application/x-tar" => &[".tar"],
        "application/gzip" => &[".tar.gz", ".tgz"],
        "application/x-bzip2" => &[".tar.bz2", ".tbz2"],
        "application/x-xz" => &[".tar.xz", ".txz"],
        "application/zstd" => &[".tar.zst", ".tzst"],
        _ => &[],
    }
}

/// The end of the line of a file that expires (F101): `[name](att:HASH) (expires YYYY-MM-DD HH:MM UTC)`.
const EXPIRES: &str = ") (expires ";

/// The line of a file that is deleted at `expires_ms`: a Markdown link and the time in UTC.
pub fn expiring_line(name: &str, hash: &str, expires_ms: u64) -> String {
    format!("[{name}](att:{hash}{EXPIRES}{} UTC)", utc_minute(expires_ms))
}

/// The hash and the time of each file that expires in a text.
pub fn expiring_refs(text: &str) -> Vec<(String, u64)> {
    text.split('\n').filter_map(expiring_in_line).collect()
}

fn expiring_in_line(line: &str) -> Option<(String, u64)> {
    let at = line.find("](att:")?;
    let after = &line[at + 6..];
    let hash = after.get(..64)?.to_ascii_lowercase();
    let rest = after[64..].strip_prefix(EXPIRES)?;
    let when = rest.get(..16)?;
    if !valid_attachment_hash(&hash) || !rest[16..].starts_with(" UTC)") {
        return None;
    }
    Some((hash, parse_utc_minute(when)?))
}

/// `YYYY-MM-DD HH:MM` in UTC.
pub fn utc_minute(ms: u64) -> String {
    let secs = ms / 1000;
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", secs % 86_400 / 3600, secs % 3600 / 60)
}

fn parse_utc_minute(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() != 16 || b[4] != b'-' || b[7] != b'-' || b[10] != b' ' || b[13] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d, h, min) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || min > 59 {
        return None;
    }
    let days = days_from_civil(y, m, d);
    u64::try_from((days * 86_400 + h * 3600 + min * 60) * 1000).ok()
}

/// The date of a day since 1970-01-01 (H. Hinnant).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// What `expire_files` did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expired {
    /// The notes with a line that went.
    pub notes: Vec<ItemId>,
    /// The hashes of the files that went, with no other reference in the store.
    pub gone: Vec<String>,
}

/// What `purge_items` did (ADR-050).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Purged {
    /// The items that went, with the items below them.
    pub items: Vec<ItemId>,
    /// The hashes of the attachments that went, with no other reference in the store.
    pub gone: Vec<String>,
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

impl Store {
    /// Removes the line of each file whose time passed from the AI memory notes, and the bytes of
    /// a file that no other text refers to (F101). In a game data note, a capture (an item) with
    /// a time that passed goes for good, as with `purge_items` (ADR-050). The changes sync as
    /// edits of the text.
    pub fn expire_files(&mut self, now_ms: u64) -> Result<Expired> {
        let mut notes = self.memory_notes()?;
        notes.extend(self.game_notes()?);
        let notes: Vec<ItemId> = notes.into_iter().collect();
        self.expire_files_in(&notes, now_ms)
    }

    /// `expire_files` for these notes only. A note that is gone, or is no AI memory note and no
    /// game data note, is left out.
    pub fn expire_files_in(&mut self, notes: &[ItemId], now_ms: u64) -> Result<Expired> {
        self.batch(|s| {
            let mut out = Expired::default();
            let mut removed = BTreeSet::new();
            for &note in notes {
                let Ok(head) = s.get(note) else { continue };
                if s.note_of(note)? != Some(note) {
                    continue;
                }
                let game = s.is_game(note)?;
                if !game && !s.is_memory(note)? {
                    continue;
                }
                let mut texts = vec![(note, head.text)];
                texts.extend(s.subtree(note)?.into_iter().map(|(id, _, text, _)| (id, text)));
                let mut changed = false;
                let mut captures = Vec::new();
                for (id, text) in texts {
                    let mut gone = Vec::new();
                    let kept: Vec<&str> = text
                        .split('\n')
                        .filter(|l| match expiring_in_line(l) {
                            Some((hash, at)) if at <= now_ms => {
                                gone.push(hash);
                                false
                            }
                            _ => true,
                        })
                        .collect();
                    if gone.is_empty() {
                        continue;
                    }
                    changed = true;
                    if game && id != note {
                        captures.push(id);
                    } else {
                        s.save_text(id, crate::TextChange::Replace(&kept.join("\n")))?;
                        removed.extend(gone);
                    }
                }
                if !captures.is_empty() {
                    let p = s.purge_items(&captures)?;
                    out.gone.extend(p.gone);
                }
                if changed {
                    out.notes.push(note);
                }
            }
            for hash in removed {
                if !s.attachment_in_use(&hash)? {
                    s.remove_attachment(&hash)?;
                    out.gone.push(hash);
                }
            }
            Ok(out)
        })
    }

    /// Deletes items for good, for the captures of a game data note (ADR-050): the texts of
    /// each item and of the items below it become empty, the item goes to the trash, where the
    /// lists do not show an empty item, and the bytes of each attachment that no other text
    /// refers to go. The versions keep the old texts, but their attachments are gone. The
    /// changes sync as edits of the text and a move.
    pub fn purge_items(&mut self, items: &[ItemId]) -> Result<Purged> {
        self.batch(|s| {
            let mut out = Purged::default();
            let mut refs = BTreeSet::new();
            for &item in items {
                if item.is_fixed() || s.get(item).is_err() {
                    continue;
                }
                let mut ids = vec![item];
                ids.extend(s.subtree(item)?.into_iter().map(|(id, ..)| id));
                for id in &ids {
                    let text = s.get(*id)?.text;
                    if !text.is_empty() {
                        refs.extend(attachment_refs(&text));
                        s.save_text(*id, crate::TextChange::Replace(""))?;
                    }
                }
                s.delete(item)?;
                out.items.push(item);
            }
            for hash in refs {
                if !s.attachment_in_use(&hash)? {
                    s.remove_attachment(&hash)?;
                    out.gone.push(hash);
                }
            }
            Ok(out)
        })
    }

    /// The hashes of the attachments that the game data notes among `notes` refer to. The server
    /// compares them before and after a merge, to delete the bytes of purged captures.
    pub fn game_refs(&self, notes: &[ItemId]) -> Result<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        for &note in notes {
            if self.get(note).is_ok() && self.is_game(note)? {
                out.extend(self.attachments_of(note)?);
            }
        }
        Ok(out)
    }

    /// True if a text of a note, also in the trash, refers to the attachment.
    pub fn attachment_in_use(&self, hash: &str) -> Result<bool> {
        for top in [ItemId::ROOT, ItemId::TRASH] {
            if self.subtree(top)?.iter().any(|(_, _, text, _)| attachment_refs(text).iter().any(|h| h == hash)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Removes the bytes of an attachment and its row.
    pub fn remove_attachment(&mut self, hash: &str) -> Result<()> {
        if !valid_attachment_hash(hash) {
            return Ok(());
        }
        self.files.remove(hash)?;
        self.db.prepare_cached("DELETE FROM attachments WHERE hash=?1")?.execute([hash])?;
        Ok(())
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

    #[test]
    fn a_file_line_keeps_its_time_and_archives_are_known_by_their_bytes() {
        let h = "ab".repeat(32);
        // 2026-12-18 14:30 UTC, and a leap day.
        for (ms, text) in [(1_797_604_200_000u64, "2026-12-18 14:30"), (1_709_164_800_000, "2024-02-29 00:00"), (0, "1970-01-01 00:00")] {
            assert_eq!(utc_minute(ms), text);
            let line = expiring_line("a.zip", &h, ms + 59_000);
            assert_eq!(line, format!("[a.zip](att:{h}) (expires {text} UTC)"));
            assert_eq!(expiring_refs(&format!("x\n- {line}\ny")), vec![(h.clone(), ms)]);
        }
        assert!(expiring_refs(&format!("[a](att:{h}) (expires 2026-13-01 00:00 UTC)")).is_empty());
        assert!(expiring_refs(&format!("[a](att:{h})")).is_empty());
        assert_eq!(archive_kind(b"PK\x03\x04rest"), Some("application/zip"));
        assert_eq!(archive_kind(&[0x1f, 0x8b, 8]), Some("application/gzip"));
        let mut tar = vec![b'a'; 600];
        tar[257..262].copy_from_slice(b"ustar");
        assert_eq!(sniff_mime(&tar), "application/x-tar");
        assert_eq!(archive_kind(b"plain text"), None);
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
