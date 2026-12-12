//! A backup of all notes as one zip file (F079), the same in the Mac app and the web client.
//!
//! The zip holds:
//! - `notes/<title>-<end of id>.md`: each note that is not in the trash, as Markdown (an outline
//!   as a nested list). The addresses `att:<hash>` point to the files in `attachments/`, so that
//!   another Markdown app shows the images.
//! - `archive/…`: the archived notes, in the same form.
//! - `attachments/<hash>.<extension>`: the bytes of each attachment that these notes refer to.
//! - `chaoz-backup.json`: the id, file, title, tags, flags, and times of each note, and the
//!   attachments, also the ones with no bytes on this device.
//!
//! The entries are stored, not compressed: the images are compressed already, and the writer
//! needs no library, also in the browser. The file is at most 4 GiB (no ZIP64).

use crate::{Flag, ItemId, NoteFilter, Result, Store, attachment_refs, markdown, sniff_mime};
use std::collections::BTreeMap;
use std::io::Write;

/// What a backup holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupSummary {
    pub notes: usize,
    pub attachments: usize,
    /// Attachments that the notes refer to, with no bytes on this device.
    pub missing: usize,
    pub bytes: u64,
}

impl Store {
    /// The hashes of the attachments that the notes of a backup refer to, each once, sorted.
    pub fn backup_attachments(&self) -> Result<Vec<String>> {
        let mut out = std::collections::BTreeSet::new();
        for note in self.backup_notes()? {
            out.extend(self.attachments_of(note.0)?);
        }
        Ok(out.into_iter().collect())
    }

    /// Writes the backup to `out`. `bytes` gives the bytes of an attachment, or None; the Mac app
    /// and the command-line tool pass `|h| store.attachment_bytes(h)`, the web client the files of
    /// the browser. `now_ms` is the time of the backup.
    pub fn backup(
        &self,
        out: &mut dyn Write,
        now_ms: u64,
        bytes: &mut dyn FnMut(&str) -> Result<Option<Vec<u8>>>,
    ) -> Result<BackupSummary> {
        let mut zip = Zip::new(out, now_ms);
        let mut files: BTreeMap<String, String> = BTreeMap::new();
        let mut missing = Vec::new();
        for hash in self.backup_attachments()? {
            match bytes(&hash)? {
                Some(b) => {
                    let name = format!("attachments/{hash}{}", extension(sniff_mime(&b)));
                    zip.add(&name, &b)?;
                    files.insert(hash, name);
                }
                None => missing.push(hash),
            }
        }

        let mut json = String::from("{\n  \"format\": 1,\n");
        json.push_str(&format!("  \"made_ms\": {now_ms},\n  \"notes\": [\n"));
        let mut used = std::collections::HashSet::new();
        let notes = self.backup_notes()?;
        for (i, (id, archived)) in notes.iter().enumerate() {
            let item = self.get(*id)?;
            let mut text = self.note_content(*id)?.markdown();
            if !text.ends_with('\n') {
                text.push('\n');
            }
            let text = link_files(&text, &files);
            let dir = if *archived { "archive" } else { "notes" };
            let mut name = format!("{dir}/{}", file_name(&item.text, *id));
            while !used.insert(name.clone()) {
                name = name.replace(".md", "-1.md");
            }
            zip.add(&name, text.as_bytes())?;
            let (pinned, _) = self.flag(*id, Flag::Pinned)?;
            let tags: Vec<String> = markdown::tags(&text).iter().map(|t| quote(t)).collect();
            json.push_str(&format!(
                "    {{ \"id\": {}, \"file\": {}, \"title\": {}, \"tags\": [{}], \"pinned\": {pinned}, \"archived\": {archived}, \"created_ms\": {}, \"changed_ms\": {} }}{}\n",
                quote(&id.to_string()),
                quote(&name),
                quote(&title(&item.text)),
                tags.join(", "),
                item.created_ms,
                item.changed_ms,
                if i + 1 < notes.len() { "," } else { "" }
            ));
        }
        json.push_str("  ],\n  \"attachments\": [");
        json.push_str(&files.iter().map(|(h, f)| format!("\n    {{ \"hash\": {}, \"file\": {} }}", quote(h), quote(f))).collect::<Vec<_>>().join(","));
        json.push_str("\n  ],\n  \"missing_attachments\": [");
        json.push_str(&missing.iter().map(|h| quote(h)).collect::<Vec<_>>().join(", "));
        json.push_str("]\n}\n");
        zip.add("chaoz-backup.json", json.as_bytes())?;
        let size = zip.finish()?;
        Ok(BackupSummary { notes: notes.len(), attachments: files.len(), missing: missing.len(), bytes: size })
    }

    /// The notes of a backup: the notes not in the trash, then the archived notes (true).
    fn backup_notes(&self) -> Result<Vec<(ItemId, bool)>> {
        let mut out: Vec<(ItemId, bool)> = self.notes_with(&NoteFilter::All, usize::MAX >> 1, true)?.into_iter().map(|n| (n, false)).collect();
        out.extend(self.notes(&NoteFilter::Archived, usize::MAX >> 1)?.into_iter().map(|n| (n, true)));
        Ok(out)
    }
}

/// The title of a note: its first line with text, with no heading marks.
fn title(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    line.trim_start_matches('#').trim().chars().take(120).collect()
}

/// A file name from the title and the end of the id, so that two notes with one title differ.
fn file_name(text: &str, id: ItemId) -> String {
    let slug: String = title(text)
        .chars()
        .map(|c| if c.is_alphanumeric() { c.to_lowercase().next().unwrap_or(c) } else { '-' })
        .collect();
    let slug: Vec<&str> = slug.split('-').filter(|p| !p.is_empty()).collect();
    let slug: String = slug.join("-").chars().take(60).collect();
    let id = id.to_string();
    let short = &id[id.len() - 8..];
    if slug.is_empty() { format!("{short}.md") } else { format!("{slug}-{short}.md") }
}

/// The text with each `att:<hash>` that has a file replaced by the path of the file, from the
/// folder of the note.
fn link_files(text: &str, files: &BTreeMap<String, String>) -> String {
    let mut out = text.to_string();
    for hash in attachment_refs(text) {
        if let Some(file) = files.get(&hash) {
            out = out.replace(&format!("att:{hash}"), &format!("../{file}"));
        }
    }
    out
}

fn extension(mime: &str) -> &'static str {
    match mime {
        "image/png" => ".png",
        "image/jpeg" => ".jpg",
        "image/gif" => ".gif",
        "image/webp" => ".webp",
        "image/heic" => ".heic",
        "application/pdf" => ".pdf",
        "text/plain" => ".txt",
        _ => "",
    }
}

/// A JSON string.
fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A writer of a zip file with stored entries.
struct Zip<'a> {
    out: &'a mut dyn Write,
    at: u64,
    time: u16,
    date: u16,
    central: Vec<u8>,
    count: u16,
}

impl<'a> Zip<'a> {
    fn new(out: &'a mut dyn Write, now_ms: u64) -> Self {
        let (time, date) = dos_time(now_ms);
        Zip { out, at: 0, time, date, central: Vec::new(), count: 0 }
    }

    fn add(&mut self, name: &str, data: &[u8]) -> Result<()> {
        let too_big = || crate::Error::Text("the backup is larger than 4 GiB".into());
        let offset = u32::try_from(self.at).map_err(|_| too_big())?;
        let size = u32::try_from(data.len()).map_err(|_| too_big())?;
        self.count = self.count.checked_add(1).ok_or_else(|| crate::Error::Text("too many files for a backup".into()))?;
        let crc = crc32(data);
        let n = name.as_bytes();
        let (time, date) = (self.time, self.date);
        // Bit 11: the name is UTF-8.
        let common = |h: &mut Vec<u8>| {
            h.extend(20u16.to_le_bytes()); // version needed
            h.extend((1u16 << 11).to_le_bytes());
            h.extend(0u16.to_le_bytes()); // stored
            h.extend(time.to_le_bytes());
            h.extend(date.to_le_bytes());
            h.extend(crc.to_le_bytes());
            h.extend(size.to_le_bytes());
            h.extend(size.to_le_bytes());
            h.extend((n.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes()); // extra
        };
        let mut local = 0x04034b50u32.to_le_bytes().to_vec();
        common(&mut local);
        local.extend(n);
        self.write(&local)?;
        self.write(data)?;

        self.central.extend(0x02014b50u32.to_le_bytes());
        self.central.extend(20u16.to_le_bytes()); // made by
        let mut c = Vec::new();
        common(&mut c);
        self.central.extend(c);
        self.central.extend([0u8; 6]); // comment length, disk, internal attributes
        self.central.extend(0u32.to_le_bytes()); // external attributes
        self.central.extend(offset.to_le_bytes());
        self.central.extend(n);
        Ok(())
    }

    fn write(&mut self, b: &[u8]) -> Result<()> {
        self.out.write_all(b).map_err(|e| crate::Error::Text(format!("backup: {e}")))?;
        self.at += b.len() as u64;
        Ok(())
    }

    /// Writes the directory; gives the size of the file.
    fn finish(mut self) -> Result<u64> {
        let start = u32::try_from(self.at).map_err(|_| crate::Error::Text("the backup is larger than 4 GiB".into()))?;
        let central = std::mem::take(&mut self.central);
        self.write(&central)?;
        let mut end = 0x06054b50u32.to_le_bytes().to_vec();
        end.extend([0u8; 4]); // disks
        end.extend(self.count.to_le_bytes());
        end.extend(self.count.to_le_bytes());
        end.extend((central.len() as u32).to_le_bytes());
        end.extend(start.to_le_bytes());
        end.extend(0u16.to_le_bytes());
        self.write(&end)?;
        self.out.flush().map_err(|e| crate::Error::Text(format!("backup: {e}")))?;
        Ok(self.at)
    }
}

fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, v) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
            }
            *v = c;
        }
        t
    });
    !data.iter().fold(!0u32, |c, &b| table[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8))
}

/// The time and date of MS-DOS, in UTC, for a time in ms since 1970.
fn dos_time(ms: u64) -> (u16, u16) {
    let secs = ms / 1000;
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // The civil date of a day number (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let year = year.clamp(1980, 2107);
    let time = ((rem / 3600) << 11 | (rem % 3600 / 60) << 5 | (rem % 60) / 2) as u16;
    let date = (((year - 1980) << 9) | (month << 5) | day) as u16;
    (time, date)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Position, State};

    #[test]
    fn crc_and_date_are_right() {
        assert_eq!(crc32(b"123456789"), 0xCBF43926);
        // 2026-12-09 13:45:30 UTC.
        let (t, d) = dos_time(1_797_000_000_000 - 1_797_000_000_000 % 86_400_000 + (13 * 3600 + 45 * 60 + 30) * 1000);
        assert_eq!(t, 13 << 11 | 45 << 5 | 15);
        assert_eq!(d >> 9, 2026 - 1980);
    }

    #[test]
    fn the_backup_has_each_note_its_attachments_and_an_index() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().join("s.db")).unwrap();
        let png = [&[0x89, b'P', b'N', b'G'][..], &[7u8; 60]].concat();
        let a = s.put_attachment(&png).unwrap();
        let note = s.create(Position::LastIn(ItemId::ROOT), &format!("Trip \"Lisbon\"\n#travel\n![map](att:{})", a.hash)).unwrap();
        let outline = s.create(Position::LastIn(ItemId::ROOT), "List").unwrap();
        let milk = s.create(Position::LastIn(outline), "milk").unwrap();
        s.set_state(milk, State::Done).unwrap();
        let old = s.create(Position::LastIn(ItemId::ROOT), "Old").unwrap();
        s.set_flag(old, Flag::Archived, true).unwrap();
        // F092: an AI memory note is in the backup too.
        let memory = s.create(Position::LastIn(ItemId::ROOT), "Memory #ai-memory").unwrap();
        let gone = s.create(Position::LastIn(ItemId::ROOT), "Gone").unwrap();
        s.delete(gone).unwrap();
        let missing = "cd".repeat(32);
        s.create(Position::LastIn(ItemId::ROOT), &format!("Lost [f](att:{missing})")).unwrap();

        let mut out = Vec::new();
        let sum = s.backup(&mut out, 1_797_000_000_000, &mut |h| s.attachment_bytes(h)).unwrap();
        assert_eq!(sum, BackupSummary { notes: 5, attachments: 1, missing: 1, bytes: out.len() as u64 });

        let mut z = zip::ZipArchive::new(std::io::Cursor::new(out)).unwrap();
        let read = |z: &mut zip::ZipArchive<_>, name: &str| {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut z.by_name(name).unwrap(), &mut s).unwrap();
            s
        };
        let names: Vec<String> = z.file_names().map(str::to_string).collect();
        let end = |id: ItemId| id.to_string()[28..].to_string();
        let trip = format!("notes/trip-lisbon-{}.md", end(note));
        assert!(names.contains(&trip), "{names:?}");
        assert!(names.contains(&format!("archive/old-{}.md", end(old))), "{names:?}");
        assert!(!names.iter().any(|n| n.contains("gone")), "{names:?}");
        assert!(names.iter().any(|n| n.starts_with("notes/") && n.contains(&end(memory))), "{names:?}");
        let img = format!("attachments/{}.png", a.hash);
        assert!(names.contains(&img));
        assert_eq!(read(&mut z, &trip), format!("Trip \"Lisbon\"\n#travel\n![map](../{img})\n"));
        assert_eq!(read(&mut z, &format!("notes/list-{}.md", end(outline))), "List\n\n- [x] milk\n");
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut z.by_name(&img).unwrap(), &mut b).unwrap();
        assert_eq!(b, png);
        let json = read(&mut z, "chaoz-backup.json");
        assert!(json.contains(r#""title": "Trip \"Lisbon\"", "tags": ["travel"]"#), "{json}");
        assert!(json.contains(&format!("\"missing_attachments\": [\"{missing}\"]")), "{json}");
        assert!(json.contains("\"archived\": true"));
    }

    #[test]
    fn an_empty_store_gives_a_zip_with_the_index() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path().join("s.db")).unwrap();
        let mut out = Vec::new();
        s.backup(&mut out, 0, &mut |_| Ok(None)).unwrap();
        let z = zip::ZipArchive::new(std::io::Cursor::new(out)).unwrap();
        assert_eq!(z.file_names().collect::<Vec<_>>(), ["chaoz-backup.json"]);
    }
}
