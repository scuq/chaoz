//! The Markdown parser of the core: CommonMark with task lists, tables, and strikethrough (ADR-012).
//!
//! The parser is the truth for the structure of a text, for example tasks and named subitems
//! (ADR-002). The styler of an editor is for the display only, and a test compares the two
//! (ADR-006). Positions are in UTF-16 units, as in the editors.

use pulldown_cmark::{Event, Options, Parser, Tag};

/// The kind of a Markdown span.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpanKind {
    /// A heading of level 1 to 6.
    Heading(u8),
    Emphasis,
    Strong,
    Strikethrough,
    /// Inline code, with its backticks.
    Code,
    /// A fenced or indented code block, with its fence lines.
    CodeBlock,
    /// A link, from `[` to `)`.
    Link,
    Quote,
    ListItem,
    /// The marker `[ ]` or `[x]` of a task list item.
    Task { done: bool },
    Table,
}

/// One span of the structure of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    /// The start in UTF-16 units.
    pub start: usize,
    /// The length in UTF-16 units.
    pub len: usize,
    pub kind: SpanKind,
}

/// The spans of the text, in the order of their start.
pub fn spans(text: &str) -> Vec<Span> {
    // UTF-16 offset of each byte offset at a character boundary.
    let mut u16_at = vec![0usize; text.len() + 1];
    let mut u = 0;
    for (b, c) in text.char_indices() {
        u16_at[b] = u;
        u += c.len_utf16();
    }
    u16_at[text.len()] = u;
    let opts = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    let mut out = Vec::new();
    for (ev, r) in Parser::new_ext(text, opts).into_offset_iter() {
        let kind = match ev {
            Event::Start(Tag::Heading { level, .. }) => SpanKind::Heading(level as u8),
            Event::Start(Tag::Emphasis) => SpanKind::Emphasis,
            Event::Start(Tag::Strong) => SpanKind::Strong,
            Event::Start(Tag::Strikethrough) => SpanKind::Strikethrough,
            Event::Start(Tag::CodeBlock(_)) => SpanKind::CodeBlock,
            Event::Start(Tag::Link { .. }) => SpanKind::Link,
            Event::Start(Tag::BlockQuote(_)) => SpanKind::Quote,
            Event::Start(Tag::Item) => SpanKind::ListItem,
            Event::Start(Tag::Table(_)) => SpanKind::Table,
            Event::Code(_) => SpanKind::Code,
            Event::TaskListMarker(done) => SpanKind::Task { done },
            _ => continue,
        };
        let (s, e) = (u16_at[r.start], u16_at[r.end]);
        out.push(Span { start: s, len: e - s, kind });
    }
    out.sort_by_key(|s| s.start);
    out
}

/// True for a line that has one or more tags and nothing else: the tag line of a note when it is
/// the second line (F075, web/app/src/lib/tagline.js).
pub fn is_tag_line(line: &str) -> bool {
    let mut words = line.split_whitespace().peekable();
    words.peek().is_some()
        && words.all(|w| w.strip_prefix('#').is_some_and(|r| r.chars().next().is_some_and(char::is_alphanumeric) && !is_colour(r)))
}

/// The text with `tag` on the tag line of the note, or on a new tag line under the title, as
/// + Tag adds it (F075, F084). None if the title line or the tag line has the tag (case ignored).
pub fn add_to_tag_line(text: &str, tag: &str) -> Option<String> {
    let (title, rest) = text.split_once('\n').map_or((text, None), |(t, r)| (t, Some(r)));
    let second = rest.map(|r| r.split_once('\n').map_or(r, |(l, _)| l));
    let line = second.filter(|l| is_tag_line(l));
    let has = |l: &str| tags(l).iter().any(|t| t.eq_ignore_ascii_case(tag));
    if has(title) || line.is_some_and(has) {
        return None;
    }
    let mut out = String::with_capacity(text.len() + tag.len() + 2);
    match line {
        Some(l) => {
            let end = title.len() + 1 + l.trim_end().len();
            out.push_str(&text[..end]);
            out.push_str(" #");
            out.push_str(tag);
            out.push_str(&text[end..]);
        }
        None => {
            out.push_str(title);
            out.push_str("\n#");
            out.push_str(tag);
            out.push_str(&text[title.len()..]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(text: &str, kind: SpanKind) -> Vec<String> {
        let u: Vec<u16> = text.encode_utf16().collect();
        spans(text)
            .into_iter()
            .filter(|s| s.kind == kind)
            .map(|s| String::from_utf16(&u[s.start..s.start + s.len]).unwrap())
            .collect()
    }

    #[test]
    fn spans_cover_their_marks_in_utf16() {
        let t = "## Tö **do** 😀 *it*\n\n- [x] `a` ~~b~~ [c](d)\n\n> q\n\n```\nx\n```\n";
        assert_eq!(find(t, SpanKind::Heading(2)), ["## Tö **do** 😀 *it*\n"]);
        assert_eq!(find(t, SpanKind::Strong), ["**do**"]);
        assert_eq!(find(t, SpanKind::Emphasis), ["*it*"]);
        assert_eq!(find(t, SpanKind::Task { done: true }), ["[x]"]);
        assert_eq!(find(t, SpanKind::Code), ["`a`"]);
        assert_eq!(find(t, SpanKind::Strikethrough), ["~~b~~"]);
        assert_eq!(find(t, SpanKind::Link), ["[c](d)"]);
        assert_eq!(find(t, SpanKind::Quote), ["> q\n"]);
        assert_eq!(find(t, SpanKind::CodeBlock), ["```\nx\n```"]);
    }
}

/// True if the line opens or closes a fenced code block: up to three spaces, then ``` or ~~~.
fn is_fence(line: &str) -> bool {
    let t = line.trim_start_matches(' ');
    line.len() - t.len() <= 3 && (t.starts_with("```") || t.starts_with("~~~"))
}

/// True for the text after "#" of a colour code: 6 or 8 hex digits, as in #E05252 or #141414, or
/// 3 or 4 hex digits with a letter, as in #fff. #2027 and #123 stay tags. A colour is not a tag
/// (ADR-046).
pub fn is_colour(word: &str) -> bool {
    word.bytes().all(|b| b.is_ascii_hexdigit())
        && match word.len() {
            6 | 8 => true,
            3 | 4 => word.bytes().any(|b| b.is_ascii_alphabetic()),
            _ => false,
        }
}

/// The #tags of a text, in the order of their first use, each once (case ignored). A tag starts
/// with "#" at the start of a line or after a space, then a letter or digit, up to the next space;
/// "/" nests tags, as in #area/project. A colour code such as #E05252 is not a tag (ADR-046).
/// Tags in code blocks and code spans do not count. The editor styler marks the same tags (F024).
pub fn tags(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut fence = false;
    for line in text.lines() {
        if is_fence(line) {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        let b = line.as_bytes();
        let mut i = 0;
        let mut code = false;
        while i < b.len() {
            match b[i] {
                b'`' => code = !code,
                b'\\' => i += 1,
                b'#' if !code && (i == 0 || b[i - 1] == b' ' || b[i - 1] == b'\t') => {
                    let rest = &line[i + 1..];
                    if rest.chars().next().is_some_and(char::is_alphanumeric) {
                        let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
                        let tag = rest[..end].trim_end_matches(|c: char| ".,;:!?)]}\"'/".contains(c));
                        if !tag.is_empty() && !is_colour(tag) && !out.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                            out.push(tag.to_string());
                        }
                        i += end;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
    out
}

/// The headings of a text outside code blocks, in order: the level (1 to 6) and the text, with no
/// "#" marks around it. A heading is a line with 1 to 6 "#", a space, and text, as in "## Plan"
/// (F102). A tag line such as "#work" is not a heading.
pub fn headings(text: &str) -> Vec<(u8, String)> {
    heading_lines(text).into_iter().map(|(_, l, t)| (l, t)).collect()
}

/// The headings of a text outside code blocks, each with the index of its line in `text.lines()`.
pub fn heading_lines(text: &str) -> Vec<(usize, u8, String)> {
    let mut out = Vec::new();
    let mut fence = false;
    for (i, line) in text.lines().enumerate() {
        if is_fence(line) {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if let Some((level, h)) = heading(line) {
            out.push((i, level, h));
        }
    }
    out
}

/// The level and the text of a heading line, or None.
fn heading(line: &str) -> Option<(u8, String)> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let hashes = t.bytes().take_while(|b| *b == b'#').count();
    if !(1..=6).contains(&hashes) || !(t[hashes..].starts_with(' ') || t[hashes..].starts_with('\t')) {
        return None;
    }
    let text = t[hashes..].trim().trim_end_matches('#').trim_end();
    (!text.is_empty()).then(|| (hashes as u8, text.to_string()))
}

/// A kind of open task in a text (ADR-047): an open task line of the user.
pub const TASK_HUMAN: u8 = 1;
/// An open task line of an agent: its text starts with the word @ai, as in "- [ ] @ai build".
pub const TASK_AI: u8 = 2;
/// The text starts with the word @ai: an outline item with an open state is then an AI todo.
pub const ITEM_AI: u8 = 4;

/// True if the text starts with the word @ai (spaces before it do not count).
pub fn starts_with_ai(text: &str) -> bool {
    text.trim_start().strip_prefix("@ai").is_some_and(|r| r.is_empty() || r.starts_with(char::is_whitespace))
}

/// True if the text has an open task line, such as "- [ ] call", outside code blocks.
pub fn has_open_task(text: &str) -> bool {
    task_kinds(text) & (TASK_HUMAN | TASK_AI) != 0
}

/// The kinds of open tasks in a text, as bits: TASK_HUMAN, TASK_AI, and ITEM_AI (ADR-047).
/// Task lines in code blocks do not count.
pub fn task_kinds(text: &str) -> u8 {
    let mut kinds = if starts_with_ai(text) { ITEM_AI } else { 0 };
    let mut fence = false;
    for line in text.lines() {
        if is_fence(line) {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if let Some(body) = open_task_body(line) {
            kinds |= if starts_with_ai(body) { TASK_AI } else { TASK_HUMAN };
        }
    }
    kinds
}

/// The text after the box of an open task line, such as "call" of "- [ ] call", or None.
fn open_task_body(line: &str) -> Option<&str> {
    let mut t = line.trim_start();
    while let Some(r) = t.strip_prefix('>') {
        t = r.trim_start();
    }
    let after = if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
        Some(r)
    } else {
        let d = t.bytes().take_while(u8::is_ascii_digit).count();
        (d > 0 && d <= 9).then(|| t[d..].strip_prefix(". ").or_else(|| t[d..].strip_prefix(") "))).flatten()
    }?;
    if after == "[ ]" { Some("") } else { after.strip_prefix("[ ] ") }
}

/// The reminder of a task (ADR-047): the time as "YYYY-MM-DD HH:MM" in local time, and the text of
/// the task without the mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskReminder {
    /// True for a task line "- [ ] ..." in the text; false for the first line of an outline item,
    /// which reminds only while the item is an open task.
    pub line: bool,
    pub at: String,
    pub text: String,
}

/// The first reminder mark in `s`: "@YYYY-MM-DD", "@YYYY-MM-DD HH:MM" or "@YYYY-MM-DDTHH:MM", at
/// the start or after a space, and then the end or a space. Gives the range of the mark and the
/// time; with no time, 09:00.
pub fn find_reminder(s: &str) -> Option<(usize, usize, String)> {
    let b = s.as_bytes();
    let digits = |from: usize, n: usize| b.len() >= from + n && b[from..from + n].iter().all(u8::is_ascii_digit);
    let num = |from: usize, n: usize| s[from..from + n].parse::<u32>().unwrap_or(0);
    let mut i = 0;
    while let Some(k) = s[i..].find('@') {
        let at = i + k;
        i = at + 1;
        if at > 0 && !b[at - 1].is_ascii_whitespace() {
            continue;
        }
        let d = at + 1;
        if !(digits(d, 4) && b.get(d + 4) == Some(&b'-') && digits(d + 5, 2) && b.get(d + 7) == Some(&b'-') && digits(d + 8, 2)) {
            continue;
        }
        let (month, day) = (num(d + 5, 2), num(d + 8, 2));
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            continue;
        }
        let mut end = d + 10;
        let mut time = "09:00".to_string();
        let t = end + 1;
        if matches!(b.get(end), Some(b' ' | b'T')) && digits(t, 2) && b.get(t + 2) == Some(&b':') && digits(t + 3, 2) && num(t, 2) < 24 && num(t + 3, 2) < 60 {
            time = s[t..t + 5].to_string();
            end = t + 5;
        }
        if end < b.len() && !b[end].is_ascii_whitespace() {
            continue;
        }
        return Some((at, end, format!("{} {time}", &s[d..d + 10])));
    }
    None
}

/// The text without the reminder mark, with the spaces around it made one.
fn without_reminder(s: &str, from: usize, to: usize) -> String {
    format!("{} {}", s[..from].trim_end(), s[to..].trim_start()).trim().to_string()
}

/// The reminders of a text (ADR-047): one for each open task line with a mark @DATE outside code
/// blocks, and one for the first line of the text if it has a mark and is no task line, for an
/// outline item. A done task has none.
pub fn reminders(text: &str) -> Vec<TaskReminder> {
    let mut out = Vec::new();
    if let Some(first) = text.lines().next()
        && open_task_body(first).is_none()
        && let Some((a, b, at)) = find_reminder(first)
    {
        out.push(TaskReminder { line: false, at, text: without_reminder(first, a, b) });
    }
    let mut fence = false;
    for line in text.lines() {
        if is_fence(line) {
            fence = !fence;
            continue;
        }
        if !fence
            && let Some(body) = open_task_body(line)
            && let Some((a, b, at)) = find_reminder(body)
        {
            out.push(TaskReminder { line: true, at, text: without_reminder(body, a, b) });
        }
    }
    out
}

/// The text with "@ai " put after the box of each open task line outside code blocks that does
/// not have it and that is not in `before`, the text before the change (ADR-047). The MCP tools
/// mark the new tasks of an agent with it.
pub fn mark_ai_tasks(text: &str, before: &str) -> String {
    let old: std::collections::HashSet<&str> = before.lines().map(str::trim).collect();
    let mut out = String::with_capacity(text.len() + 16);
    let mut fence = false;
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if is_fence(line) {
            fence = !fence;
        } else if !fence
            && let Some(body) = open_task_body(line.trim_end_matches('\r'))
            && !starts_with_ai(body)
            && !old.contains(line.trim())
        {
            let bare = line.trim_end_matches('\r');
            if body.is_empty() {
                // "- [ ]" with no text.
                out.push_str(bare);
                out.push_str(" @ai");
                out.push_str(&line[bare.len()..]);
            } else {
                let at = bare.len() - body.len();
                out.push_str(&line[..at]);
                out.push_str("@ai ");
                out.push_str(&line[at..]);
            }
            continue;
        }
        out.push_str(line);
    }
    out
}

#[cfg(test)]
mod tag_tests {
    use super::*;

    #[test]
    fn tags_are_found_outside_code() {
        let t = "# Title #one\nText #two, and #Area/Project. Not a#tag, not # heading.\n\
                 `#code` and #one again and #ONE\n```\n#fenced\n```\n#3d-print/";
        assert_eq!(tags(t), vec!["one", "two", "Area/Project", "3d-print"]);
    }

    #[test]
    fn headings_are_found_outside_code() {
        let t = "# Title\n#ai-memory\n\n## Plan ##\ntext\n   ### Deep\n    #### code by indent\n```\n## fenced\n```\n#\tTab\n####### seven\n##";
        assert_eq!(
            headings(t),
            vec![(1, "Title".into()), (2, "Plan".into()), (3, "Deep".into()), (1, "Tab".into())]
        );
    }

    #[test]
    fn open_tasks_are_found() {
        assert!(has_open_task("x\n- [ ] call"));
        assert!(has_open_task("> 1. [ ] quoted"));
        assert!(!has_open_task("- [x] done\n```\n- [ ] in code\n```"));
        assert!(!has_open_task("[ ] no list mark"));
    }

    #[test]
    fn reminders_are_found_on_open_tasks() {
        let r = |line, at: &str, text: &str| TaskReminder { line, at: at.into(), text: text.into() };
        assert_eq!(
            reminders("T\n- [ ] call Anna @2026-12-22 14:30\n- [ ] @ai build @2026-12-23\n- [x] done @2026-12-24\n```\n- [ ] @2026-12-25\n```"),
            [r(true, "2026-12-22 14:30", "call Anna"), r(true, "2026-12-23 09:00", "@ai build")]
        );
        assert_eq!(reminders("deploy @2026-12-22T08:05 now"), [r(false, "2026-12-22 08:05", "deploy now")]);
        assert!(reminders("- [ ] a@2026-12-22 b @2026-13-01 c @2026-12-22x @2026-12-2").is_empty());
        assert_eq!(find_reminder("x @2026-12-22 25:00"), Some((2, 13, "2026-12-22 09:00".into())));
    }

    #[test]
    fn ai_tasks_are_apart_from_human_tasks() {
        assert_eq!(task_kinds("x\n- [ ] call"), TASK_HUMAN);
        assert_eq!(task_kinds("x\n- [ ] @ai build\n- [x] @ai done"), TASK_AI);
        assert_eq!(task_kinds("x\n- [ ] @ai build\n1. [ ] mine"), TASK_AI | TASK_HUMAN);
        assert_eq!(task_kinds("x\n- [ ] @aim high"), TASK_HUMAN);
        assert_eq!(task_kinds("@ai rebuild the image"), ITEM_AI);
        assert_eq!(task_kinds("```\n- [ ] @ai in code\n```"), 0);
        let before = "T\n- [ ] old";
        let after = "T\n- [ ] old\n- [ ] new\n  - [ ] @ai has it\n- [x] done\n```\n- [ ] code\n```\n- [ ]";
        assert_eq!(mark_ai_tasks(after, before), "T\n- [ ] old\n- [ ] @ai new\n  - [ ] @ai has it\n- [x] done\n```\n- [ ] code\n```\n- [ ] @ai");
    }

    #[test]
    fn a_tag_goes_on_the_tag_line_under_the_title() {
        assert_eq!(add_to_tag_line("Title", "ai").as_deref(), Some("Title\n#ai"));
        assert_eq!(add_to_tag_line("Title\n\nbody", "ai").as_deref(), Some("Title\n#ai\n\nbody"));
        assert_eq!(add_to_tag_line("Title\n#list #scifi \nbody", "ai").as_deref(), Some("Title\n#list #scifi #ai \nbody"));
        assert_eq!(add_to_tag_line("Title\n#list #AI", "ai"), None);
        assert_eq!(add_to_tag_line("Plan #work\n\nship", "work"), None);
        // A body with the tag does not count: the tag line shows the tags of the note.
        assert_eq!(add_to_tag_line("Title\nsome #ai text", "ai").as_deref(), Some("Title\n#ai\nsome #ai text"));
        assert_eq!(add_to_tag_line("", "ai").as_deref(), Some("\n#ai"));
        assert!(is_tag_line(" #a #b/c ") && !is_tag_line("") && !is_tag_line("#a b") && !is_tag_line("# heading"));
        assert!(!is_tag_line("#E05252") && !is_tag_line("#ai #141414"));
    }

    #[test]
    fn a_colour_code_is_not_a_tag() {
        let t = "Logo #repo/jad\nCrimson: #E05252, gray #141414 and #fff; alpha #141414cc #abcd.\n#13857 #2027 #123 #12345 #face1 #E05252x #bad";
        assert_eq!(tags(t), vec!["repo/jad", "13857", "2027", "123", "12345", "face1", "E05252x"]);
        assert!(is_colour("E05252") && is_colour("141414") && is_colour("fff") && !is_colour("ai") && !is_colour("12345"));
        assert!(!is_colour("2027") && is_colour("1f2a") && !is_colour("cafe12x"));
    }
}
