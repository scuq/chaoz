//! Chunks of the text of an item for the search index.
//!
//! A save re-indexes only the chunks that changed, so a save of a long note stays inside
//! the save budget of principle 1. A chunk ends at the end of a line. The decision to end
//! a chunk depends on a hash of that line, so an edit changes the boundaries only near the edit.

/// A text up to this size in bytes is one chunk.
const SMALL: usize = 8 * 1024;
/// A chunk ends after a line whose hash is 0 modulo this number: about 16 lines per chunk.
const EVERY: u64 = 16;
/// A chunk ends at the first line end after this size in bytes, whatever the hash.
const MAX: usize = 32 * 1024;

/// The chunks of a text: the start of each chunk in UTF-16 units, and its text.
pub(crate) fn split(text: &str) -> Vec<(usize, &str)> {
    if text.len() <= SMALL {
        return vec![(0, text)];
    }
    let mut out = Vec::new();
    let (mut start, mut start_u16, mut u16) = (0usize, 0usize, 0usize);
    let mut line_start = 0usize;
    for (i, _) in text.match_indices('\n') {
        let end = i + 1;
        let line = &text[line_start..end];
        u16 += line.encode_utf16().count();
        if fnv(line.as_bytes()).is_multiple_of(EVERY) || end - start >= MAX {
            out.push((start_u16, &text[start..end]));
            start = end;
            start_u16 = u16;
        }
        line_start = end;
    }
    if start < text.len() {
        out.push((start_u16, &text[start..]));
    }
    out
}

fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &c in b {
        h ^= c as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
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
}
