//! Chunks of the text of an item for the search index.
//!
//! A save re-indexes only the chunks that changed, so a save of a long note stays inside
//! the save budget of principle 1. A chunk ends at the end of a line, or in a long line after a
//! word. The decision to end a chunk depends on a hash of that line or of the next word, and on
//! the text from the start of the chunk, so an edit changes the boundaries only near the edit.
//!
//! `update` changes the chunks of an item after an edit: it splits again only from the chunk
//! before the edit until the new boundaries meet the old ones, and it gives each chunk an order
//! key, not its position in the text, so the chunks after the edit do not change (F052).

use crate::Result;
use rusqlite::{Connection, params};

/// A text up to this size in bytes is one chunk.
const SMALL: usize = 8 * 1024;
/// A chunk ends after a line whose hash is 0 modulo this number: about 16 lines per chunk.
const EVERY: u64 = 16;
/// A chunk ends at the first line end after this size in bytes, whatever the hash.
const MAX: usize = 32 * 1024;
/// In a line longer than this in bytes, a chunk can end after a space...
const LONG_LINE: usize = 1024;
/// ...if the word after the space has a hash of 0 modulo this number: about 64 words per chunk.
const WORDS: u64 = 64;
/// The order keys of new chunks have this gap, so that a chunk fits between two others.
const GAP: i64 = 1 << 20;

/// The end in bytes of the chunk that starts at the byte `from` of a text longer than SMALL.
/// The end depends only on the text from `from`.
fn chunk_end(text: &str, from: usize) -> usize {
    let b = text.as_bytes();
    let mut line = from;
    let mut i = from;
    while i < b.len() {
        match b[i] {
            b'\n' => {
                let end = i + 1;
                if fnv(&b[line..end]).is_multiple_of(EVERY) || end - from >= MAX {
                    return end;
                }
                line = end;
            }
            b' ' if i + 1 - line >= LONG_LINE => {
                let word_end = b[i + 1..].iter().position(|&c| c == b' ' || c == b'\n').map_or(b.len(), |p| i + 1 + p);
                if fnv(&b[i + 1..word_end]).is_multiple_of(WORDS) {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    b.len()
}

/// The byte ranges of the chunks of a text from the byte `from`, where a chunk starts.
fn ranges_from(text: &str, from: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
    let small = text.len() <= SMALL;
    let mut at = from;
    std::iter::from_fn(move || {
        if at >= text.len() {
            return None;
        }
        let end = if small { text.len() } else { chunk_end(text, at) };
        let r = (at, end);
        at = end;
        Some(r)
    })
}

/// The chunks of a text: the start of each chunk in UTF-16 units, and its text.
#[cfg(test)]
fn split(text: &str) -> Vec<(usize, &str)> {
    let mut u16 = 0;
    ranges_from(text, 0)
        .map(|(a, b)| {
            let start = u16;
            u16 += utf16_len(&text[a..b]);
            (start, &text[a..b])
        })
        .collect()
}

/// The length of a text in UTF-16 units.
pub(crate) fn utf16_len(s: &str) -> usize {
    // Each byte that starts a character counts one unit, and a character of four bytes two.
    s.bytes().map(|c| (c & 0xC0 != 0x80) as usize + (c >= 0xF0) as usize).sum()
}

fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &c in b {
        h ^= c as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// One chunk of the index: its row, its order key, and its bytes in the text.
#[derive(Clone, Debug)]
struct Chunk {
    rowid: i64,
    ord: i64,
    at: usize,
    len: usize,
}

/// The text of an item as its chunks have it. The cache of an open document keeps it, so that a
/// save reads no chunk from the store.
#[derive(Clone, Debug, Default)]
pub(crate) struct Chunks {
    text: String,
    list: Vec<Chunk>,
}

impl Chunks {
    /// The text that the chunks have.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The chunks of an item in the store.
    pub(crate) fn load(db: &Connection, item: i64) -> Result<Chunks> {
        let mut c = Chunks::default();
        let mut st = db.prepare_cached("SELECT rowid, ord, text FROM chunks WHERE item=?1 ORDER BY ord")?;
        let mut rows = st.query([item])?;
        while let Some(r) = rows.next()? {
            let text: String = r.get(2)?;
            c.list.push(Chunk { rowid: r.get(0)?, ord: r.get(1)?, at: c.text.len(), len: text.len() });
            c.text.push_str(&text);
        }
        Ok(c)
    }
}

/// What an update changed.
pub(crate) struct Update {
    /// True if a chunk changed: the text of the item changed.
    pub changed: bool,
    /// True if a changed chunk has a character of a tag or a task.
    pub marks: bool,
}

/// Makes the chunks of an item equal to the chunks of `text`. Only the chunks near the edit
/// change: the edit is where the text and the text of `old` start and end to differ.
pub(crate) fn update(db: &Connection, item: i64, old: &mut Chunks, text: String) -> Result<Update> {
    let (o, n) = (old.text.as_bytes(), text.as_bytes());
    let mut prefix = o.iter().zip(n).take_while(|(a, b)| a == b).count();
    if prefix == o.len() && prefix == n.len() {
        return Ok(Update { changed: false, marks: false });
    }
    while !text.is_char_boundary(prefix) {
        prefix -= 1;
    }
    let most = o.len().min(n.len()) - prefix;
    let suffix = o.iter().rev().zip(n.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
    let delta = n.len() as i64 - o.len() as i64;
    // From the chunk before the first changed chunk: the end of a chunk after a word depends on
    // the word after it. A small text is one chunk, and a change of the size rule starts at 0.
    let small = o.len() <= SMALL || n.len() <= SMALL;
    let first = old.list.iter().position(|c| c.at + c.len > prefix).unwrap_or(old.list.len());
    let a = if small { 0 } else { first.saturating_sub(1) };
    let from = old.list.get(a).map_or(0, |c| c.at);
    // Split again until a new end is an old end in the part after the edit: from there the
    // chunks are the same as before.
    let mut new: Vec<(usize, usize)> = Vec::new();
    let mut b = old.list.len();
    for (s, e) in ranges_from(&text, from) {
        new.push((s, e));
        if !small && e >= n.len() - suffix && e < n.len() {
            let at_old = e as i64 - delta;
            if let Ok(k) = old.list.binary_search_by_key(&at_old, |c| (c.at + c.len) as i64) {
                b = k + 1;
                break;
            }
        }
    }
    // Old chunks a..b become the new ranges. The same text at the start and at the end stays.
    let same = |c: &Chunk, r: &(usize, usize)| old.text[c.at..c.at + c.len] == text[r.0..r.1];
    let mut keep_head = 0;
    while a + keep_head < b && keep_head < new.len() && same(&old.list[a + keep_head], &new[keep_head]) {
        keep_head += 1;
    }
    let mut keep_tail = 0;
    while keep_tail < new.len() - keep_head
        && a + keep_head + keep_tail < b
        && same(&old.list[b - 1 - keep_tail], &new[new.len() - 1 - keep_tail])
    {
        keep_tail += 1;
    }
    let gone = &old.list[a + keep_head..b - keep_tail];
    let made = &new[keep_head..new.len() - keep_tail];
    // '@' for the mark @ai of an AI todo (ADR-047).
    let marks = |t: &str| t.contains(['#', '[', '`', '~', '@']);
    let found = gone.iter().any(|c| marks(&old.text[c.at..c.at + c.len])) || made.iter().any(|r| marks(&text[r.0..r.1]));
    let mut del = db.prepare_cached("DELETE FROM chunks WHERE rowid=?1")?;
    for c in gone {
        del.execute([c.rowid])?;
    }
    // Order keys between the chunk before and the chunk after.
    let lo = if a + keep_head > 0 { Some(old.list[a + keep_head - 1].ord) } else { None };
    let hi = old.list.get(b - keep_tail).map(|c| c.ord);
    let count = made.len() as i64;
    let ords: Vec<i64> = match (lo, hi) {
        (Some(l), Some(h)) if h - l > count => (1..=count).map(|i| l + (h - l) * i / (count + 1)).collect(),
        (Some(_), Some(_)) => Vec::new(),
        (Some(l), None) => (1..=count).map(|i| l + GAP * i).collect(),
        (None, Some(h)) => (1..=count).rev().map(|i| h - GAP * i).collect(),
        (None, None) => (1..=count).map(|i| GAP * i).collect(),
    };
    let mut insert = db.prepare_cached("INSERT INTO chunks(item, ord, len16, text) VALUES(?1, ?2, ?3, ?4)")?;
    let mut list: Vec<Chunk> = Vec::with_capacity(old.list.len() + made.len());
    list.extend(old.list[..a + keep_head].iter().cloned());
    let renumber = ords.len() != made.len();
    for (k, r) in made.iter().enumerate() {
        let t = &text[r.0..r.1];
        let ord = ords.get(k).copied().unwrap_or(0);
        insert.execute(params![item, ord, utf16_len(t) as i64, t])?;
        list.push(Chunk { rowid: db.last_insert_rowid(), ord, at: r.0, len: r.1 - r.0 });
    }
    for c in &old.list[b - keep_tail..] {
        list.push(Chunk { at: (c.at as i64 + delta) as usize, ..c.clone() });
    }
    // The chunks before the edit kept their place, so their bytes did not move.
    for (c, r) in list[a..a + keep_head].iter_mut().zip(&new[..keep_head]) {
        c.at = r.0;
    }
    if renumber {
        // No room between two order keys: each chunk of the item gets a new key, once.
        let mut set = db.prepare_cached("UPDATE chunks SET ord=?1 WHERE rowid=?2")?;
        for (i, c) in list.iter_mut().enumerate() {
            c.ord = GAP * (i as i64 + 1);
            set.execute(params![c.ord, c.rowid])?;
        }
    }
    let changed = !gone.is_empty() || !made.is_empty();
    old.list = list;
    old.text = text;
    Ok(Update { changed, marks: found })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(lines: usize) -> String {
        (0..lines).map(|i| format!("line {i} with some words in it\n")).collect()
    }

    #[test]
    fn a_small_text_is_one_chunk() {
        assert_eq!(split("abc"), vec![(0, "abc")]);
        assert_eq!(split(""), Vec::<(usize, &str)>::new());
    }

    #[test]
    fn chunks_cover_the_text_with_correct_utf16_starts() {
        let t = format!("{}ü😀 end", doc(5_000));
        let c = split(&t);
        assert!(c.len() > 10);
        assert_eq!(c.iter().map(|x| x.1).collect::<String>(), t);
        let mut u = 0;
        for (s, x) in &c {
            assert_eq!(*s, u);
            u += x.encode_utf16().count();
        }
        for s in ["", "abc", "ü", "😀a", "a😀ü\n"] {
            assert_eq!(utf16_len(s), s.encode_utf16().count(), "{s}");
        }
    }

    #[test]
    fn an_edit_changes_only_chunks_near_it() {
        let t = doc(5_000);
        let mid = t.len() / 2;
        let at = t[mid..].find('\n').unwrap() + mid;
        let e = format!("{} new words{}", &t[..at], &t[at..]);
        let a: std::collections::HashSet<&str> = split(&t).into_iter().map(|x| x.1).collect();
        let changed = split(&e).into_iter().filter(|x| !a.contains(x.1)).count();
        assert!(changed <= 2, "{changed} chunks changed");
    }

    /// After each edit the chunks are the chunks that a split of the whole text gives, in
    /// their order, with their lengths, and the store has them.
    #[test]
    fn an_update_gives_the_chunks_of_the_whole_text() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE chunks(rowid INTEGER PRIMARY KEY, item INTEGER NOT NULL, ord INTEGER NOT NULL, text TEXT NOT NULL, len16 INTEGER);",
        )
        .unwrap();
        let words: Vec<String> = (0..3_000).map(|i| format!("w{i}")).collect();
        let mut text = format!("{}{}\n{}", doc(2_000), words.join(" "), doc(500));
        let mut c = Chunks::load(&db, 1).unwrap();
        update(&db, 1, &mut c, text.clone()).unwrap();
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for round in 0..300 {
            let mut at = next(text.len() + 1);
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            let mut end = (at + next(40)).min(text.len());
            while !text.is_char_boundary(end) {
                end += 1;
            }
            let long = "long ".repeat(400);
            let insert = ["", "x", " ", "\n", "new words here ", "😀", "line\nline\n", long.as_str()][next(8)];
            text.replace_range(at..end, insert);
            // Now and then the text of the store, as after an open: no cache.
            if round % 50 == 49 {
                c = Chunks::load(&db, 1).unwrap();
            }
            update(&db, 1, &mut c, text.clone()).unwrap();
            let want: Vec<&str> = split(&text).into_iter().map(|x| x.1).collect();
            let got: Vec<&str> = c.list.iter().map(|k| &c.text[k.at..k.at + k.len]).collect();
            assert_eq!(got, want, "round {round}");
            let stored: Vec<(String, i64)> = db
                .prepare("SELECT text, len16 FROM chunks WHERE item=1 ORDER BY ord")
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .map(|x| x.unwrap())
                .collect();
            assert_eq!(stored.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), want, "round {round}");
            assert!(stored.iter().all(|(t, n)| *n as usize == t.encode_utf16().count()));
        }
        // Text that does not change writes nothing.
        let before = db.total_changes();
        let u = update(&db, 1, &mut c, text.clone()).unwrap();
        assert!(!u.changed && db.total_changes() == before);
        // An empty text has no chunk.
        update(&db, 1, &mut c, String::new()).unwrap();
        assert_eq!(db.query_row("SELECT count(*) FROM chunks", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn a_long_line_has_chunks_that_end_after_a_word() {
        let words: Vec<String> = (0..4_000).map(|i| format!("w{i}")).collect();
        let t = format!("{}\n{}", words.join(" "), doc(10));
        let c = split(&t);
        assert!(c.len() > 10, "{} chunks", c.len());
        assert_eq!(c.iter().map(|x| x.1).collect::<String>(), t);
        for (_, x) in &c[..c.len() - 2] {
            assert!(x.ends_with(' ') || x.ends_with('\n'), "{x:?}");
        }
    }
}
