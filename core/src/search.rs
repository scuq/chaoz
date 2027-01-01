//! The global search over each item (principle 3, F002).
//!
//! The index is FTS5 on the text chunks of ADR-037. A hit is a chunk: the search maps it to its
//! item, gives each item once, and gives the position of the first match in the text of the item.

use crate::{ItemId, Result, Store};
use std::collections::HashSet;

/// The order of the results.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// Newest first while the last word is a prefix. With complete words: by relevance when the
    /// query has few matches, else newest first (ADR-001).
    #[default]
    Auto,
    /// The most recently changed text first.
    Newest,
    /// The best match first. Slow for a word that is in very many items.
    Relevance,
}

/// Settings of one search.
#[derive(Clone, Copy, Debug)]
pub struct SearchOptions {
    /// The maximum number of items.
    pub limit: usize,
    pub order: Order,
    /// Also give items in the trash.
    pub include_trash: bool,
    /// Also give items of archived notes. The archive is for browsing only (F080), so the
    /// default leaves them out.
    pub include_archived: bool,
    /// Also give items of AI memory notes (ADR-044). The user's clients leave them out; the
    /// agents see them.
    pub include_memory: bool,
    /// Also give items of game data notes of nyx24 (ADR-050): the agents, and a search in the
    /// view Game Builds.
    pub include_game: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        SearchOptions { limit: 20, order: Order::Auto, include_trash: false, include_archived: false, include_memory: false, include_game: false }
    }
}

/// One item that matches a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub item: ItemId,
    /// The start of the first match in the text of the item, in UTF-16 units, for the editor.
    pub position: usize,
    /// The length of the first match in UTF-16 units.
    pub length: usize,
    /// Text around the first match, on one line.
    pub snippet: String,
    /// The start and the length of the first match in the snippet, in UTF-16 units.
    pub snippet_match: (usize, usize),
}

/// A search engine over the items of a store. FTS5 is the first one; another engine can replace it.
pub trait Search {
    /// The items that contain each word of the query. The last word is a prefix unless the query
    /// ends with a space or has one character. Text in double quotes is a phrase.
    fn search(&self, query: &str, opts: SearchOptions) -> Result<Vec<SearchHit>>;
    /// The items with the most recent changes, for an empty query.
    fn recent(&self, limit: usize) -> Result<Vec<ItemId>>;
    /// The notes (the items right under the root) with the most recent changes, newest first. A
    /// change of an item below a note counts for the note.
    fn recent_notes(&self, limit: usize) -> Result<Vec<ItemId>>;
}

/// With this number of matching chunks or fewer, `Order::Auto` orders by relevance (bm25).
const RELEVANCE_MAX: usize = 2_000;
/// Characters of the snippet before and after the first match.
const SNIPPET_BEFORE: usize = 40;
const SNIPPET_AFTER: usize = 80;
const OPEN: char = '\u{1}';
const CLOSE: char = '\u{2}';

impl Search for Store {
    fn search(&self, query: &str, opts: SearchOptions) -> Result<Vec<SearchHit>> {
        self.search_filtered(query, opts, None)
    }

    fn recent(&self, limit: usize) -> Result<Vec<ItemId>> {
        let mut st = self.db.prepare_cached("SELECT id FROM items WHERE parent IS NOT NULL ORDER BY changed DESC")?;
        let mut rows = st.query([])?;
        let mut out = Vec::new();
        while out.len() < limit {
            let Some(r) = rows.next()? else { break };
            let id: ItemId = r.get(0)?;
            if self.visible(id, false)? {
                out.push(id);
            }
        }
        Ok(out)
    }

    fn recent_notes(&self, limit: usize) -> Result<Vec<ItemId>> {
        // A local change of an item also sets the changed time of its note (Store::touch_note).
        // The literal root id, so that SQLite uses the partial index items_notes.
        let mut st = self.db.prepare_cached(
            "SELECT id FROM items INDEXED BY items_notes WHERE parent = x'00000000000000000000000000000000' ORDER BY changed DESC LIMIT ?1",
        )?;
        let ids = st.query_map([limit as i64], |r| r.get(0))?;
        Ok(ids.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

impl Store {
    /// As `Search::search`, but only in the notes of `notes`: for a server that gives a user
    /// only the notes that the user can read (ADR-029). An item in the trash is in no note.
    pub fn search_in(&self, query: &str, opts: SearchOptions, notes: &HashSet<ItemId>) -> Result<Vec<SearchHit>> {
        self.search_filtered(query, opts, Some(notes))
    }

    fn search_filtered(&self, query: &str, opts: SearchOptions, notes: Option<&HashSet<ItemId>>) -> Result<Vec<SearchHit>> {
        let Some((q, prefix)) = fts_query(query) else {
            return Ok(Vec::new());
        };
        // A prefix without a prefix index makes FTS5 merge the lists of each word with this
        // prefix. That costs time for each execution, so the search runs one query only:
        // while the user types a word, newest first. With complete words, Auto counts the
        // matches first and orders few matches by relevance.
        let order = match opts.order {
            Order::Auto if prefix => Order::Newest,
            Order::Auto => {
                let n: i64 = self
                    .db
                    .prepare_cached("SELECT count(*) FROM (SELECT rowid FROM search WHERE search MATCH ?1 LIMIT ?2)")?
                    .query_row(rusqlite::params![q, RELEVANCE_MAX as i64 + 1], |r| r.get(0))?;
                if n as usize <= RELEVANCE_MAX { Order::Relevance } else { Order::Newest }
            }
            o => o,
        };
        let sql = if order == Order::Relevance {
            "SELECT i.id, c.item, c.ord, highlight(search, 0, char(1), char(2)) FROM search
             JOIN chunks c ON c.rowid = search.rowid JOIN items i ON i.rowid = c.item
             WHERE search MATCH ?1 ORDER BY rank"
        } else {
            "SELECT i.id, c.item, c.ord, highlight(search, 0, char(1), char(2)) FROM search
             JOIN chunks c ON c.rowid = search.rowid JOIN items i ON i.rowid = c.item
             WHERE search MATCH ?1 ORDER BY search.rowid DESC"
        };
        let mut st = self.db.prepare_cached(sql)?;
        let mut rows = st.query([&q])?;
        let memory = if opts.include_memory { None } else { Some(self.memory_notes()?) };
        let game = if opts.include_game { None } else { Some(self.game_notes()?) };
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        while out.len() < opts.limit {
            let Some(r) = rows.next()? else { break };
            let id: ItemId = r.get(0)?;
            if !seen.insert(id) || !self.visible(id, opts.include_trash)? {
                continue;
            }
            let note = self.note_of(id)?;
            if let Some(notes) = notes
                && !note.is_some_and(|n| notes.contains(&n))
            {
                continue;
            }
            if !opts.include_archived
                && let Some(n) = note
                && self.flag(n, crate::Flag::Archived)?.0
            {
                continue;
            }
            if let Some(n) = note
                && (memory.as_ref().is_some_and(|m| m.contains(&n)) || game.as_ref().is_some_and(|g| g.contains(&n)))
            {
                continue;
            }
            let start = self.chunk_start(r.get(1)?, r.get(2)?)?;
            let marked: String = r.get(3)?;
            out.push(hit(id, start, &marked));
        }
        Ok(out)
    }
}

impl Store {
    /// The start of a chunk in the text of its item, in UTF-16 units: the length of the chunks
    /// before it. A chunk of schema 2 has no length: its text gives it.
    pub(crate) fn chunk_start(&self, item: i64, ord: i64) -> Result<usize> {
        let mut st = self.db.prepare_cached("SELECT len16, CASE WHEN len16 IS NULL THEN text END FROM chunks WHERE item=?1 AND ord<?2")?;
        let mut rows = st.query(rusqlite::params![item, ord])?;
        let mut start = 0;
        while let Some(r) = rows.next()? {
            start += match r.get::<_, Option<i64>>(0)? {
                Some(n) => n as usize,
                None => crate::chunks::utf16_len(&r.get::<_, String>(1)?),
            };
        }
        Ok(start)
    }

    /// True if the item is below the root, or with `trash` also below the trash.
    fn visible(&self, id: ItemId, trash: bool) -> Result<bool> {
        Ok(self.is_ancestor(ItemId::ROOT, id)? || (trash && self.is_ancestor(ItemId::TRASH, id)?))
    }
}

/// The FTS5 query for the text that the user typed, and true if its last word is a prefix.
/// None if the text has no word.
fn fts_query(input: &str) -> Option<(String, bool)> {
    let mut parts: Vec<(String, bool)> = Vec::new(); // (text, is phrase)
    let mut chars = input.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '"' {
            chars.next();
            let p: String = chars.by_ref().take_while(|&c| c != '"').collect();
            parts.push((p, true));
        } else {
            let mut w = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() || c == '"' {
                    break;
                }
                w.push(c);
                chars.next();
            }
            parts.push((w, false));
        }
    }
    parts.retain(|(t, _)| t.chars().any(char::is_alphanumeric));
    // A prefix of one character matches nearly each item and has no prefix index: it is a word.
    let prefix_last =
        !input.ends_with(char::is_whitespace) && parts.last().is_some_and(|p| !p.1 && p.0.chars().count() >= 2);
    let n = parts.len();
    let q: Vec<String> = parts
        .iter()
        .enumerate()
        .map(|(i, (t, _))| {
            let s = format!("\"{}\"", t.replace('"', "\"\""));
            if i + 1 == n && prefix_last { s + "*" } else { s }
        })
        .collect();
    if q.is_empty() { None } else { Some((q.join(" "), prefix_last)) }
}

/// A hit from a chunk whose matches are between OPEN and CLOSE.
fn hit(item: ItemId, chunk_start: usize, marked: &str) -> SearchHit {
    let Some(open) = marked.find(OPEN) else {
        let text: String = marked.chars().take(SNIPPET_AFTER).collect();
        return SearchHit { item, position: chunk_start, length: 0, snippet: one_line(&text), snippet_match: (0, 0) };
    };
    let close = marked[open..].find(CLOSE).map_or(marked.len(), |c| open + c);
    let before = &marked[..open];
    let matched = &marked[open + 1..close];
    let after = if close < marked.len() { &marked[close + 1..] } else { "" };
    let position = chunk_start + before.encode_utf16().count();
    let length = matched.encode_utf16().count();
    let clean = |s: &str| s.replace([OPEN, CLOSE], "");
    let head: String = {
        let b: Vec<char> = before.chars().collect();
        let from = b.len().saturating_sub(SNIPPET_BEFORE);
        let mut h: String = b[from..].iter().collect();
        if let Some(nl) = h.rfind('\n') {
            h = h[nl + 1..].to_string();
        }
        h
    };
    let tail: String = clean(after).chars().take_while(|&c| c != '\n').take(SNIPPET_AFTER).collect();
    let head = one_line(&head);
    let matched = one_line(matched);
    let snippet_match = (head.encode_utf16().count(), matched.encode_utf16().count());
    SearchHit { item, position, length, snippet: format!("{head}{matched}{tail}"), snippet_match }
}

fn one_line(s: &str) -> String {
    s.replace(['\n', '\r', '\t'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_quotes_words_and_makes_the_last_word_a_prefix() {
        let q = |s: &str, p: bool| Some((s.to_string(), p));
        assert_eq!(fts_query("hel"), q("\"hel\"*", true));
        assert_eq!(fts_query("hello wor"), q("\"hello\" \"wor\"*", true));
        assert_eq!(fts_query("hello "), q("\"hello\"", false));
        assert_eq!(fts_query("\"big cat\" sa"), q("\"big cat\" \"sa\"*", true));
        assert_eq!(fts_query("\"big cat\""), q("\"big cat\"", false));
        assert_eq!(fts_query("a AND b OR -c NEAR"), q("\"a\" \"AND\" \"b\" \"OR\" \"-c\" \"NEAR\"*", true));
        assert_eq!(fts_query("q"), q("\"q\"", false));
        assert_eq!(fts_query("  +++ "), None);
        assert_eq!(fts_query(""), None);
    }

    #[test]
    fn a_hit_gives_the_position_in_the_item_and_a_snippet() {
        let h = hit(ItemId::ROOT, 100, "first line\nsome text \u{1}word\u{2} after \u{1}word\u{2} more\nnext");
        assert_eq!(h.position, 100 + "first line\nsome text ".encode_utf16().count());
        assert_eq!(h.length, 4);
        assert_eq!(h.snippet, "some text word after word more");
        assert_eq!(h.snippet_match, (10, 4));
    }
}
