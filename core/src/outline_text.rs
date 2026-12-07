//! Lines of text as the items of an outline (F061): the rules of a paste in the apps (F017,
//! `hierarchy` in web/app/src/lib/outline.js and `OutlineModel.hierarchy` in the Mac app).
//!
//! - Each line that is not empty is one item. Empty lines go.
//! - The indent gives the level: a tab counts as four spaces. A line one step to the right of
//!   the line above is its child; a jump of more steps is one level only.
//! - A list mark goes: `-`, `*`, `+`, `1.`, or `1)`, then a space.
//! - `[ ]` makes an open task, `[x]` or `[X]` a done task.

use crate::{ItemId, Position, Result, State, Store};

/// One line of an outline text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineLine {
    /// 0 for an item at the top of the text.
    pub depth: usize,
    pub text: String,
    pub state: State,
}

/// The items of an outline text, in their order.
pub fn parse_outline(text: &str) -> Vec<OutlineLine> {
    let mut out = Vec::new();
    let mut widths: Vec<usize> = Vec::new();
    for line in text.split(['\n', '\r']) {
        let mut width = 0;
        let mut rest = line;
        while let Some(c) = rest.chars().next().filter(|c| *c == ' ' || *c == '\t') {
            width += if c == '\t' { 4 } else { 1 };
            rest = &rest[1..];
        }
        let mut t = rest.trim();
        if t.is_empty() {
            continue;
        }
        t = strip_mark(t);
        let mut state = State::None;
        if let Some(after) = t.strip_prefix("[ ]") {
            state = State::Open;
            t = after.trim_start();
        } else if let Some(after) = t.strip_prefix("[x]").or_else(|| t.strip_prefix("[X]")) {
            state = State::Done;
            t = after.trim_start();
        }
        while widths.last().is_some_and(|w| *w >= width) {
            widths.pop();
        }
        out.push(OutlineLine { depth: widths.len(), text: t.to_string(), state });
        widths.push(width);
    }
    out
}

/// The text without a list mark and the space after it.
fn strip_mark(t: &str) -> &str {
    let b = t.as_bytes();
    let end = if matches!(b[0], b'-' | b'*' | b'+') {
        1
    } else {
        let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
        if (1..=9).contains(&digits) && matches!(b.get(digits), Some(b'.' | b')')) { digits + 1 } else { return t }
    };
    match t[end..].chars().next() {
        Some(c) if c.is_whitespace() => t[end..].trim_start(),
        _ => t,
    }
}

impl Store {
    /// Adds the lines as items below `parent`: the items at depth 0 go after `after`, or at the
    /// end of `parent`. All in one transaction. Gives the ids of the new items, in order.
    pub fn add_outline(&mut self, parent: ItemId, after: Option<ItemId>, lines: &[OutlineLine]) -> Result<Vec<ItemId>> {
        self.batch(|s| {
            let mut ids = Vec::with_capacity(lines.len());
            // The last item at each depth: the parent of the next line one level deeper.
            let mut stack: Vec<ItemId> = Vec::new();
            let mut last_top = after;
            for l in lines {
                let depth = l.depth.min(stack.len());
                stack.truncate(depth);
                let pos = match (depth, last_top) {
                    (0, Some(a)) => Position::After(a),
                    (0, None) => Position::LastIn(parent),
                    _ => Position::LastIn(stack[depth - 1]),
                };
                let id = s.create(pos, &l.text)?;
                if l.state != State::None {
                    s.set_state(id, l.state)?;
                }
                if depth == 0 {
                    last_top = Some(id);
                }
                stack.push(id);
                ids.push(id);
            }
            Ok(ids)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<(usize, &'static str, State)> {
        parse_outline(text).into_iter().map(|l| (l.depth, &*Box::leak(l.text.into_boxed_str()), l.state)).collect()
    }

    #[test]
    fn indent_marks_and_tasks() {
        let t = "- a\n  - [ ] b\n\t* [x] c\n    d\n\n+ 1. e\n2) [X] f\r\ng";
        assert_eq!(
            lines(t),
            vec![
                (0, "a", State::None),
                (1, "b", State::Open),
                (2, "c", State::Done),
                (2, "d", State::None),
                (0, "1. e", State::None),
                (0, "f", State::Done),
                (0, "g", State::None),
            ]
        );
    }

    #[test]
    fn a_jump_is_one_level() {
        assert_eq!(lines("a\n        b\n    c\n  d"), vec![(0, "a", State::None), (1, "b", State::None), (1, "c", State::None), (1, "d", State::None)]);
    }

    #[test]
    fn a_mark_needs_a_space() {
        assert_eq!(lines("-x\n1.5 kg\n[x]done"), vec![(0, "-x", State::None), (0, "1.5 kg", State::None), (0, "done", State::Done)]);
    }

    #[test]
    fn add_outline_makes_the_tree_after_an_item() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().join("s.db")).unwrap();
        let note = s.create(Position::LastIn(ItemId::ROOT), "Note").unwrap();
        let first = s.create(Position::LastIn(note), "first").unwrap();
        s.create(Position::LastIn(note), "last").unwrap();
        let ids = s.add_outline(note, Some(first), &parse_outline("- x\n  - [ ] y\n- z")).unwrap();
        assert_eq!(ids.len(), 3);
        let tree: Vec<(String, State)> = s.subtree(note).unwrap().into_iter().map(|(_, _, t, st)| (t, st)).collect();
        assert_eq!(
            tree,
            vec![
                ("first".into(), State::None),
                ("x".into(), State::None),
                ("y".into(), State::Open),
                ("z".into(), State::None),
                ("last".into(), State::None)
            ]
        );
        assert_eq!(s.note_content(note).unwrap().markdown(), "Note\n\n- first\n- x\n  - [ ] y\n- z\n- last");
    }
}
