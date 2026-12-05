//! Export of an item and its children as Markdown.
//!
//! The text of the item comes first. A marker line `<!-- outline:ID -->` (ADR-022) becomes the
//! outline of that child at its place; the other children follow as list items: the first line
//! after the list mark, the other lines indented below it. A task is a task list item.

use chaoz_core::{ItemId, State, Store};
use std::collections::HashSet;

pub fn markdown(s: &Store, id: ItemId) -> chaoz_core::Result<String> {
    let text = s.get(id)?.text;
    let children = s.children(id)?;
    let mut used = HashSet::new();
    let mut out = String::new();
    for line in text.lines() {
        if let Some(m) = marker(line) {
            if let Some(c) = m.parse::<ItemId>().ok().filter(|c| children.contains(c)) {
                if used.insert(c) {
                    list_item(s, c, 0, &mut out)?;
                }
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    let rest: Vec<ItemId> = children.into_iter().filter(|c| !used.contains(c)).collect();
    if !rest.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        for c in rest {
            list_item(s, c, 0, &mut out)?;
        }
    }
    Ok(out)
}

/// The id in a marker line of an outline; None for any other line.
fn marker(line: &str) -> Option<&str> {
    line.trim().strip_prefix("<!-- outline:")?.strip_suffix(" -->")
}

fn list_item(s: &Store, id: ItemId, depth: usize, out: &mut String) -> chaoz_core::Result<()> {
    let it = s.get(id)?;
    let indent = "  ".repeat(depth);
    let mark = match it.state {
        State::None => "- ",
        State::Open => "- [ ] ",
        State::Done => "- [x] ",
    };
    let mut lines = it.text.lines();
    out.push_str(&format!("{indent}{mark}{}\n", lines.next().unwrap_or("")));
    for l in lines {
        if l.is_empty() {
            out.push('\n');
        } else {
            out.push_str(&format!("{indent}  {l}\n"));
        }
    }
    for c in s.children(id)? {
        list_item(s, c, depth + 1, out)?;
    }
    Ok(())
}

/// A file name from the title and the end of the id, so that two items with one title differ.
pub fn file_name(text: &str, id: ItemId) -> String {
    let slug: String = crate::title(text)
        .chars()
        .map(|c| if c.is_alphanumeric() { c.to_lowercase().next().unwrap_or(c) } else { '-' })
        .collect();
    let slug: Vec<&str> = slug.split('-').filter(|p| !p.is_empty()).collect();
    let slug: String = slug.join("-").chars().take(60).collect();
    let id = id.to_string();
    let short = &id[id.len() - 8..];
    if slug.is_empty() { format!("{short}.md") } else { format!("{slug}-{short}.md") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chaoz_core::Position::LastIn;

    #[test]
    fn children_become_a_nested_list_with_tasks() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().join("s.db")).unwrap();
        let note = s.create(LastIn(ItemId::ROOT), "# Trip\n\nPlan it.").unwrap();
        let a = s.create(LastIn(note), "Pack\nthe big bag").unwrap();
        s.create(LastIn(a), "passport").unwrap();
        let b = s.create(LastIn(note), "Book hotel").unwrap();
        s.set_state(b, State::Done).unwrap();
        assert_eq!(
            markdown(&s, note).unwrap(),
            "# Trip\n\nPlan it.\n\n- Pack\n  the big bag\n  - passport\n- [x] Book hotel\n"
        );
        assert!(file_name("# Trip: Wien & Graz!", note).starts_with("trip-wien-graz-"));
        // An outline with a marker stands at its marker (ADR-022).
        s.save_text(note, chaoz_core::TextChange::Replace(&format!("# Trip\n<!-- outline:{b} -->\nAfter."))).unwrap();
        assert_eq!(
            markdown(&s, note).unwrap(),
            "# Trip\n- [x] Book hotel\nAfter.\n\n- Pack\n  the big bag\n  - passport\n"
        );
        assert!(file_name("", note).len() == 11);
    }
}
