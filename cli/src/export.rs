//! Export of an item and its children as Markdown.
//!
//! The text of the item comes first, then the children as list items (ADR-023): the first line
//! after the list mark, the other lines indented below it. A task is a task list item. A marker
//! line `<!-- outline:ID -->` of the superseded ADR-022 does not show.

use chaoz_core::{ItemId, State, Store};

pub fn markdown(s: &Store, id: ItemId) -> chaoz_core::Result<String> {
    let text = s.get(id)?.text;
    let children = s.children(id)?;
    let mut out = String::new();
    for line in text.lines().filter(|l| !is_marker(l)) {
        out.push_str(line);
        out.push('\n');
    }
    if !children.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        for c in children {
            list_item(s, c, 0, &mut out)?;
        }
    }
    Ok(out)
}

/// A marker line of an outline (ADR-022).
fn is_marker(line: &str) -> bool {
    line.trim().strip_prefix("<!-- outline:").and_then(|r| r.strip_suffix(" -->")).is_some()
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
        // An old marker line (ADR-022) does not show; the items follow the text.
        s.save_text(note, chaoz_core::TextChange::Replace(&format!("# Trip\n<!-- outline:{b} -->\nAfter."))).unwrap();
        assert_eq!(
            markdown(&s, note).unwrap(),
            "# Trip\nAfter.\n\n- Pack\n  the big bag\n  - passport\n- [x] Book hotel\n"
        );
        assert!(file_name("", note).len() == 11);
    }
}

/// The file extension of a media type, for an exported attachment.
fn extension(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/heic" => "heic",
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        _ => "bin",
    }
}

/// Copies the attachments of a Markdown text to `dir/attachments/` and gives the text with
/// addresses relative to `dir` (F032). An attachment that the store does not have keeps its
/// address `att:`.
pub fn copy_attachments(s: &Store, md: &str, dir: &std::path::Path) -> Result<String, Box<dyn std::error::Error>> {
    let mut out = md.to_string();
    for hash in chaoz_core::attachment_refs(md) {
        let (Some(src), Some(att)) = (s.attachment_path(&hash), s.attachment(&hash)?) else { continue };
        let name = format!("attachments/{hash}.{}", extension(&att.mime));
        std::fs::create_dir_all(dir.join("attachments"))?;
        std::fs::copy(src, dir.join(&name))?;
        out = out.replace(&format!("(att:{hash})"), &format!("({name})"));
    }
    Ok(out)
}
