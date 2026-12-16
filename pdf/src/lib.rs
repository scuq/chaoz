//! A note of chaoz as a typeset PDF (F095).
//!
//! The Markdown of a text note, or the items of an outline, become a Typst document with the look
//! of chaoz: A4, the fonts of the apps, a title block with the tags, a table of contents with
//! links and page numbers, PDF bookmarks, page numbers in the footer, and the title in the header.
//! Typst lays out and writes the PDF; this crate needs no files and no network.
//!
//! The text of the note never becomes Typst markup: each piece of text goes in as a Typst string,
//! so a character such as `#`, `$` or `*` in a note stays a character.

use chaoz_core::{ItemId, State, Store};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::collections::HashMap;
use typst::diag::{FileError, FileResult, Severity};
use typst::foundations::{Bytes, Datetime};
use typst_layout::PagedDocument;
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

/// An error of the export.
#[derive(Debug)]
pub enum Error {
    Store(chaoz_core::Error),
    /// Typst could not lay out the document. The text has the messages of Typst.
    Layout(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Store(e) => write!(f, "{e}"),
            Error::Layout(m) => write!(f, "the PDF could not be made: {m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<chaoz_core::Error> for Error {
    fn from(e: chaoz_core::Error) -> Self {
        Error::Store(e)
    }
}

/// The fonts in the PDF: the fonts of the apps (ADR-045).
static FONTS: &[&[u8]] = &[
    include_bytes!("../../app/Chaoz/Resources/Fonts/Lexend-Variable.ttf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/AtkinsonHyperlegibleNext-Variable.ttf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/AtkinsonHyperlegibleNext-VariableItalic.ttf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/IBMPlexMono-Regular.otf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/IBMPlexMono-Bold.otf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/IBMPlexMono-Italic.otf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/IBMPlexMono-BoldItalic.otf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/IBMPlexSans-Regular.otf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/IBMPlexSans-Bold.otf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/IBMPlexSans-Italic.otf"),
    include_bytes!("../../app/Chaoz/Resources/Fonts/IBMPlexSans-BoldItalic.otf"),
];

/// The look: page, fonts, colors, and the functions that the body calls.
const TEMPLATE: &str = r##"
#let cz-red = rgb("#c91c2b")
#let cz-text = rgb("#141414")
#let cz-muted = luma(115)
#let cz-code = rgb("#f3f1ec")
#let cz-rule = luma(215)

#set document(title: CZ-TITLE, keywords: CZ-TAGS, author: "chaoz")
#set page(
  paper: "a4",
  margin: (left: 2.3cm, right: 2.3cm, top: 2.6cm, bottom: 2.5cm),
  header: context {
    if here().page() > 1 {
      set text(8.5pt, fill: cz-muted)
      block(width: 100%, stroke: (bottom: 0.4pt + cz-rule), inset: (bottom: 5pt))[#CZ-TITLE #h(1fr) #CZ-DATE]
    }
  },
  footer: context {
    set text(8.5pt, fill: cz-muted)
    h(1fr)
    [Page #counter(page).display() of #counter(page).final().first()]
  },
)
#set text(font: ("Lexend", "IBM Plex Sans"), size: 10.5pt, fill: cz-text, lang: "en", hyphenate: false)
#set par(leading: 0.72em, spacing: 1.05em, justify: false)
// Lexend has no italic, and Typst makes none: each word of an emphasis leans, so a line can still
// break between the words.
#show emph: it => {
  show regex("\\S+"): w => box(skew(ax: -11deg, reflow: false, w))
  it.body
}
#set heading(numbering: none)
#show heading: set text(fill: cz-red, weight: "bold")
#show heading.where(level: 1): set text(16pt)
#show heading.where(level: 2): set text(13pt)
#show heading.where(level: 3): set text(11.5pt)
#show heading.where(level: 4): set text(10.5pt)
#show heading: it => block(above: 1.5em, below: 0.75em, sticky: true, it)
#show raw: set text(font: "IBM Plex Mono", size: 8.8pt)
#show raw.where(block: false): it => box(fill: cz-code, inset: (x: 2.5pt), outset: (y: 2.5pt), radius: 2pt, it)
#show raw.where(block: true): it => block(fill: cz-code, inset: 10pt, radius: 4pt, width: 100%, breakable: true, it)
#show link: it => text(fill: cz-red, underline(offset: 2pt, stroke: 0.5pt + cz-red.lighten(40%), it))
#show outline.entry.where(level: 1): set block(above: 0.8em)
#set outline.entry(fill: box(width: 1fr, repeat(text(fill: luma(175))[.], gap: 0.45em)))
#set table(stroke: 0.5pt + cz-rule, inset: (x: 7pt, y: 5pt))
#show table.cell.where(y: 0): set text(weight: "bold")

#let cz-box(done) = box(
  width: 0.8em, height: 0.8em, radius: 2pt, baseline: 0.1em,
  stroke: 0.7pt + (if done { cz-red } else { luma(110) }),
  fill: if done { cz-red } else { none },
  if done {
    place(dx: 0.15em, dy: 0.17em, curve(
      stroke: (paint: white, thickness: 1.1pt, cap: "round", join: "round"),
      curve.move((0em, 0.22em)), curve.line((0.17em, 0.4em)), curve.line((0.5em, 0em)),
    ))
  },
)
#let cz-bullet = text(fill: cz-red, sym.bullet)
#let cz-list(body) = block(above: 0.9em, below: 1em, body)
#let cz-sublist(body) = block(above: 0.5em, below: 0.5em, body)
#let cz-item(mark, body, done: false) = block(spacing: 0.5em, breakable: true, grid(
  columns: (1.35em, 1fr),
  align(right, pad(right: 0.45em, mark)),
  if done { text(fill: cz-muted, body) } else { body },
))
#let cz-quote(body) = block(inset: (left: 11pt, y: 3pt), stroke: (left: 2.5pt + cz-rule), text(fill: luma(70), body))
#let cz-rule-line() = block(above: 1.2em, below: 1.2em, line(length: 100%, stroke: 0.5pt + cz-rule))
#let cz-image(path) = block(breakable: false, layout(size => {
  let img = image(path)
  if measure(img).width > size.width { image(path, width: 100%) } else { img }
}))
#let cz-toc() = block(above: 1.2em, below: 1.6em, outline(title: text(fill: cz-red, size: 12pt)[Contents], depth: 3, indent: auto))

#block(below: 1.6em)[
  #text(22pt, weight: "bold", fill: cz-text, CZ-TITLE)
  #v(0.2em)
  #set text(9pt, fill: cz-muted)
  #for t in CZ-TAGS {
    box(fill: cz-red.lighten(88%), inset: (x: 5pt, y: 2.5pt), radius: 8pt, text(fill: cz-red, "#" + t))
    h(4pt)
  }
  #if CZ-TAGS.len() > 0 { h(4pt) }
  #CZ-DATE
]
"##;

/// A Typst string literal with the text: no character of the text is markup.
fn lit(text: &str) -> String {
    let mut s = String::with_capacity(text.len() + 2);
    s.push('"');
    for c in text.chars() {
        match c {
            '\\' => s.push_str("\\\\"),
            '"' => s.push_str("\\\""),
            '\n' => s.push_str("\\n"),
            '\r' => {}
            '\t' => s.push_str("\\t"),
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

/// The text as Typst content.
fn txt(text: &str) -> String {
    if text.is_empty() { String::new() } else { format!("#{}", lit(text)) }
}

/// The text as Typst content, with each web address in it as a link.
fn with_links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = ["https://", "http://"].iter().filter_map(|p| rest.find(p)).min() {
        let end = rest[at..].find(char::is_whitespace).map_or(rest.len(), |e| at + e);
        let url = rest[at..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}', '\'', '"']);
        let stop = at + url.len();
        out.push_str(&txt(&rest[..at]));
        if url.len() > "https://".len() {
            out.push_str(&format!("#link({})", lit(url)));
        } else {
            out.push_str(&txt(url));
        }
        rest = &rest[stop..];
    }
    out.push_str(&txt(rest));
    out
}

/// True if the bytes are an image that Typst reads.
fn is_image(b: &[u8]) -> bool {
    b.starts_with(b"\x89PNG") || b.starts_with(&[0xff, 0xd8, 0xff]) || b.starts_with(b"GIF8")
        || (b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP")
        || String::from_utf8_lossy(&b[..b.len().min(512)]).contains("<svg")
}

/// The hash of an attachment address `att:HASH`.
fn att_hash(url: &str) -> Option<&str> {
    url.strip_prefix("att:").filter(|h| chaoz_core::valid_attachment_hash(h))
}

/// One frame of the writer: the text so far of a part of the document.
enum Frame {
    /// A heading, a paragraph, emphasis, a link: content between a start and an end.
    Plain,
    List { start: Option<u64>, items: Vec<(String, Option<bool>)> },
    Item { task: Option<bool> },
    Table { aligns: Vec<Alignment>, head: Vec<String>, rows: Vec<Vec<String>>, row: Vec<String>, in_head: bool },
    Cell,
    Code { lang: String },
    Image { url: String },
}

/// The Markdown writer: from the events of pulldown-cmark to Typst content.
struct Writer<'a> {
    stack: Vec<(Frame, String)>,
    shift: usize,
    images: &'a HashMap<String, bool>,
    /// The depth of links: a web address in the text of a link is no second link.
    links: usize,
}

impl<'a> Writer<'a> {
    fn out(&mut self) -> &mut String {
        &mut self.stack.last_mut().expect("the root frame").1
    }

    fn push(&mut self, f: Frame) {
        self.stack.push((f, String::new()));
    }

    fn pop(&mut self) -> (Frame, String) {
        self.stack.pop().expect("a frame")
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => {}
            Tag::Heading { level, .. } => {
                let n = (level as usize).saturating_sub(self.shift).clamp(1, 6);
                let s = format!("#heading(level: {n})[");
                self.out().push_str(&s);
            }
            Tag::BlockQuote(_) => self.out().push_str("#cz-quote["),
            Tag::CodeBlock(kind) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(l) => l.split_whitespace().next().unwrap_or_default().to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.push(Frame::Code { lang });
            }
            Tag::List(start) => self.push(Frame::List { start, items: Vec::new() }),
            Tag::Item => self.push(Frame::Item { task: None }),
            Tag::Emphasis => self.out().push_str("#emph["),
            Tag::Strong => self.out().push_str("#strong["),
            Tag::Strikethrough => self.out().push_str("#strike["),
            Tag::Superscript => self.out().push_str("#super["),
            Tag::Subscript => self.out().push_str("#sub["),
            Tag::Link { dest_url, .. } => {
                self.links += 1;
                let s = if dest_url.starts_with("http://") || dest_url.starts_with("https://") || dest_url.starts_with("mailto:") {
                    format!("#link({})[", lit(&dest_url))
                } else {
                    "#[".to_string()
                };
                self.out().push_str(&s);
            }
            Tag::Image { dest_url, .. } => self.push(Frame::Image { url: dest_url.to_string() }),
            Tag::Table(aligns) => self.push(Frame::Table { aligns, head: Vec::new(), rows: Vec::new(), row: Vec::new(), in_head: false }),
            Tag::TableHead => {
                if let Some((Frame::Table { in_head, .. }, _)) = self.stack.last_mut() {
                    *in_head = true;
                }
            }
            Tag::TableRow => {}
            Tag::TableCell => self.push(Frame::Cell),
            Tag::FootnoteDefinition(_) | Tag::HtmlBlock | Tag::MetadataBlock(_) => self.push(Frame::Plain),
            Tag::DefinitionList | Tag::DefinitionListTitle | Tag::DefinitionListDefinition => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.out().push_str("\n\n"),
            TagEnd::Heading(_) => self.out().push_str("]\n\n"),
            TagEnd::BlockQuote(_) => self.out().push_str("]\n\n"),
            TagEnd::CodeBlock => {
                let (f, code) = self.pop();
                let Frame::Code { lang } = f else { return };
                let code = code.strip_suffix('\n').unwrap_or(&code);
                let s = if lang.is_empty() {
                    format!("#raw(block: true, {})\n\n", lit(code))
                } else {
                    format!("#raw(block: true, lang: {}, {})\n\n", lit(&lang), lit(code))
                };
                self.out().push_str(&s);
            }
            TagEnd::Item => {
                let (f, body) = self.pop();
                let Frame::Item { task } = f else { return };
                if let Some((Frame::List { items, .. }, _)) = self.stack.last_mut() {
                    items.push((body, task));
                }
            }
            TagEnd::List(_) => {
                let (f, _) = self.pop();
                let Frame::List { start, items } = f else { return };
                let nested = self.stack.iter().any(|(f, _)| matches!(f, Frame::Item { .. }));
                let mut s = String::from(if nested { "#cz-sublist[\n" } else { "#cz-list[\n" });
                for (i, (body, task)) in items.iter().enumerate() {
                    let body = body.trim_end();
                    let (mark, done) = match (task, start) {
                        (Some(d), _) => (format!("#cz-box({d})"), *d),
                        (None, Some(n)) => (format!("#text(fill: cz-muted, {})", lit(&format!("{}.", n + i as u64))), false),
                        (None, None) => ("#cz-bullet".to_string(), false),
                    };
                    s.push_str(&format!("#cz-item([{mark}], [{body}], done: {done})\n"));
                }
                s.push_str("]\n\n");
                self.out().push_str(&s);
            }
            TagEnd::Link => {
                self.links = self.links.saturating_sub(1);
                self.out().push(']')
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Superscript | TagEnd::Subscript => self.out().push(']'),
            TagEnd::Image => {
                let (f, alt) = self.pop();
                let Frame::Image { url } = f else { return };
                let s = match att_hash(&url) {
                    Some(h) if self.images.get(h) == Some(&true) => format!("#cz-image({})", lit(&format!("/att/{h}"))),
                    _ => format!("#text(fill: cz-muted)[#{}]", lit(&format!("[image: {}]", alt.trim()))),
                };
                self.out().push_str(&s);
            }
            TagEnd::TableHead => {
                if let Some((Frame::Table { head, row, in_head, .. }, _)) = self.stack.last_mut() {
                    *head = std::mem::take(row);
                    *in_head = false;
                }
            }
            TagEnd::TableRow => {
                if let Some((Frame::Table { rows, row, .. }, _)) = self.stack.last_mut() {
                    rows.push(std::mem::take(row));
                }
            }
            TagEnd::TableCell => {
                let (_, cell) = self.pop();
                if let Some((Frame::Table { row, .. }, _)) = self.stack.last_mut() {
                    row.push(cell);
                }
            }
            TagEnd::Table => {
                let (f, _) = self.pop();
                let Frame::Table { aligns, head, rows, .. } = f else { return };
                let n = aligns.len().max(head.len()).max(1);
                let align: Vec<&str> = (0..n)
                    .map(|i| match aligns.get(i) {
                        Some(Alignment::Center) => "center",
                        Some(Alignment::Right) => "right",
                        _ => "left",
                    })
                    .collect();
                let cell = |c: &String| format!("[{}]", c.trim());
                let mut s = format!("#table(columns: {n}, align: ({},), fill: (_, y) => if y == 0 {{ cz-code }},\n", align.join(", "));
                if !head.is_empty() {
                    s.push_str(&format!("table.header({}),\n", head.iter().map(cell).collect::<Vec<_>>().join(", ")));
                }
                for r in &rows {
                    let mut cells: Vec<String> = r.iter().map(cell).collect();
                    cells.resize(n, "[]".to_string());
                    s.push_str(&cells.join(", "));
                    s.push_str(",\n");
                }
                s.push_str(")\n\n");
                self.out().push_str(&s);
            }
            TagEnd::FootnoteDefinition | TagEnd::HtmlBlock | TagEnd::MetadataBlock(_) => {
                let (_, body) = self.pop();
                self.out().push_str(&body);
            }
            TagEnd::DefinitionList | TagEnd::DefinitionListTitle | TagEnd::DefinitionListDefinition => {}
        }
    }

    fn event(&mut self, e: Event) {
        match e {
            Event::Start(t) => self.start(t),
            Event::End(t) => self.end(t),
            Event::Text(t) => match self.stack.last_mut() {
                Some((Frame::Code { .. } | Frame::Image { .. }, s)) => s.push_str(&t),
                _ => {
                    let s = if self.links > 0 { txt(&t) } else { with_links(&t) };
                    self.out().push_str(&s);
                }
            },
            Event::Code(t) => {
                let s = format!("#raw({})", lit(&t));
                self.out().push_str(&s);
            }
            Event::Html(t) | Event::InlineHtml(t) => {
                let s = txt(&t);
                self.out().push_str(&s);
            }
            Event::InlineMath(t) | Event::DisplayMath(t) => {
                let s = format!("#raw({})", lit(&t));
                self.out().push_str(&s);
            }
            Event::FootnoteReference(t) => {
                let s = txt(&format!("[{t}]"));
                self.out().push_str(&s);
            }
            Event::SoftBreak => self.out().push(' '),
            Event::HardBreak => self.out().push_str("#linebreak()"),
            Event::Rule => self.out().push_str("#cz-rule-line()\n\n"),
            Event::TaskListMarker(done) => {
                if let Some((Frame::Item { task }, _)) = self.stack.iter_mut().rev().find(|(f, _)| matches!(f, Frame::Item { .. })) {
                    *task = Some(done);
                }
            }
        }
    }
}

fn md_options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
}

/// Typst content of Markdown, with heading levels moved up by `shift`.
fn markdown(md: &str, shift: usize, images: &HashMap<String, bool>) -> String {
    let mut w = Writer { stack: vec![(Frame::Plain, String::new())], shift, images, links: 0 };
    for e in Parser::new_ext(md, md_options()) {
        w.event(e);
    }
    while w.stack.len() > 1 {
        let (_, s) = w.pop();
        w.out().push_str(&s);
    }
    w.stack.pop().map(|(_, s)| s).unwrap_or_default()
}

/// The levels of the headings of the Markdown.
fn heading_levels(md: &str) -> Vec<usize> {
    Parser::new_ext(md, md_options())
        .filter_map(|e| match e {
            Event::Start(Tag::Heading { level, .. }) => Some(level as usize),
            _ => None,
        })
        .collect()
}

/// True if a line opens or closes a fence of code.
fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

/// The body of a text note without its done notes (F091), which the apps hide by default.
fn without_done_notes(body: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut task: Option<usize> = None;
    let mut fence = false;
    for line in body.split('\n') {
        if is_fence(line) {
            fence = !fence;
        }
        let indent = line.len() - line.trim_start().len();
        let t = line.trim_start();
        if !fence {
            if let Some(ti) = task
                && indent > ti
                && t.starts_with("done: ")
            {
                continue;
            }
            task = (t.starts_with("- [") || t.starts_with("* [") || t.starts_with("+ [")).then_some(indent);
        }
        out.push(line);
    }
    out.join("\n")
}

/// The parts of the body between the `[[_TOC_]]` lines.
fn split_toc(body: &str) -> (Vec<String>, bool) {
    let mut parts = vec![String::new()];
    let mut fence = false;
    let mut toc = false;
    for line in body.split('\n') {
        if is_fence(line) {
            fence = !fence;
        }
        if !fence && line.trim().eq_ignore_ascii_case("[[_TOC_]]") {
            toc = true;
            parts.push(String::new());
            continue;
        }
        let p = parts.last_mut().expect("a part");
        p.push_str(line);
        p.push('\n');
    }
    (parts, toc)
}

/// The title and the tags of a note: the first line without its tags, and the tags of the first
/// line and of the tag line.
fn head(text: &str) -> (String, Vec<String>, usize) {
    let mut lines = text.split('\n');
    let first = lines.next().unwrap_or_default();
    let second = lines.next().unwrap_or_default();
    let tag_line = chaoz_core::markdown::is_tag_line(second);
    let tags = chaoz_core::markdown::tags(&if tag_line { format!("{first}\n{second}") } else { first.to_string() });
    let title: Vec<&str> = first
        .split_whitespace()
        .filter(|w| !(w.starts_with('#') && w[1..].starts_with(|c: char| c.is_alphanumeric())))
        .collect();
    let title = title.join(" ");
    let title = title.trim_start_matches('#').trim().to_string();
    (if title.is_empty() { "Untitled".to_string() } else { title }, tags, if tag_line { 2 } else { 1 })
}

/// The Typst source of a note, and the attachments that it shows.
pub fn source(s: &Store, note: ItemId, images: &HashMap<String, bool>, date: &str) -> Result<String, Error> {
    let item = s.get(note)?;
    let (title, tags, skip) = head(&item.text);
    let body: String = item.text.split('\n').skip(skip).collect::<Vec<_>>().join("\n");
    let items = s.subtree(note)?;
    let mut doc = TEMPLATE
        .replace("CZ-TITLE", &lit(&title))
        .replace("CZ-DATE", &lit(date))
        .replace("CZ-TAGS", &format!("({})", tags.iter().map(|t| lit(t) + ",").collect::<String>()));

    let body = without_done_notes(&body);
    let levels = heading_levels(&body);
    let shift = levels.iter().min().map_or(0, |m| m - 1);
    let (parts, toc) = split_toc(&body);
    if !toc && levels.len() >= 2 {
        doc.push_str("#cz-toc()\n\n");
    }
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            doc.push_str("#cz-toc()\n\n");
        }
        doc.push_str(&markdown(p, shift, images));
    }

    // An outline: the items as nested lists, with the state of each task.
    if !items.is_empty() {
        let mut children: HashMap<ItemId, Vec<(ItemId, String, State)>> = HashMap::new();
        for (id, parent, text, st) in items {
            children.entry(parent).or_default().push((id, text, st));
        }
        fn write(of: ItemId, children: &HashMap<ItemId, Vec<(ItemId, String, State)>>, images: &HashMap<String, bool>, out: &mut String) {
            for (id, text, st) in children.get(&of).into_iter().flatten() {
                let text = text.split('\n').filter(|l| !l.trim_start().starts_with("done: ")).collect::<Vec<_>>().join("\n");
                let body = markdown(&text, 0, images);
                let mut inner = body.trim_end().to_string();
                if children.contains_key(id) {
                    inner.push_str("\n\n");
                    write(*id, children, images, &mut inner);
                }
                let (mark, done) = match st {
                    State::Open => ("#cz-box(false)", false),
                    State::Done => ("#cz-box(true)", true),
                    _ => ("#cz-bullet", false),
                };
                out.push_str(&format!("#cz-item([{mark}], [{inner}], done: {done})\n"));
            }
        }
        write(note, &children, images, &mut doc);
    }
    Ok(doc)
}

/// The world of Typst for one document: the source, the fonts, and the images.
struct Doc {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: Source,
    files: HashMap<FileId, Bytes>,
    today: (i32, u8, u8),
}

impl World for Doc {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.main.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() { Ok(self.main.clone()) } else { Err(FileError::NotSource) }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.get(&id).cloned().ok_or_else(|| FileError::NotFound(std::path::PathBuf::new()))
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }
    fn today(&self, _: Option<typst::foundations::Duration>) -> Option<Datetime> {
        Datetime::from_ymd(self.today.0, self.today.1, self.today.2)
    }
}

fn file_id(path: &str) -> FileId {
    RootedPath::new(VirtualRoot::Project, VirtualPath::new(path).expect("a valid path")).intern()
}

/// The date of a time in milliseconds since 1970, in UTC: year, month, day.
pub fn ymd(ms: u64) -> (i32, u8, u8) {
    // Days since 1970 to a civil date (Howard Hinnant's algorithm).
    let z = (ms / 86_400_000) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
    (y, m, d)
}

/// The PDF of a note. `attachment` gives the bytes of an attachment by its hash; `now_ms` is the
/// time of the export.
pub fn note_pdf(s: &Store, note: ItemId, attachment: &mut dyn FnMut(&str) -> Option<Vec<u8>>, now_ms: u64) -> Result<Vec<u8>, Error> {
    prepare(s, note, attachment, now_ms)?.render()
}

/// A note that is ready to typeset: its source and its images. It does not need the store, so
/// that the store is free while Typst lays out the pages.
pub struct Prepared {
    src: String,
    files: HashMap<FileId, Bytes>,
    today: (i32, u8, u8),
}

/// Reads the note and its images from the store. This is fast: `render` does the slow work.
pub fn prepare(s: &Store, note: ItemId, attachment: &mut dyn FnMut(&str) -> Option<Vec<u8>>, now_ms: u64) -> Result<Prepared, Error> {
    let mut images = HashMap::new();
    let mut files = HashMap::new();
    for h in s.attachments_of(note)? {
        let ok = match attachment(&h) {
            Some(b) if is_image(&b) => {
                files.insert(file_id(&format!("/att/{h}")), Bytes::new(b));
                true
            }
            _ => false,
        };
        images.insert(h, ok);
    }
    let changed = ymd(s.get(note)?.changed_ms);
    let date = format!("{:04}-{:02}-{:02}", changed.0, changed.1, changed.2);
    let src = source(s, note, &images, &date)?;
    Ok(Prepared { src, files, today: ymd(now_ms) })
}

/// The fonts of the PDF, read once for each process.
fn fonts() -> &'static (Vec<Font>, LazyHash<FontBook>) {
    static FONTS_READ: std::sync::OnceLock<(Vec<Font>, LazyHash<FontBook>)> = std::sync::OnceLock::new();
    FONTS_READ.get_or_init(|| {
        let fonts: Vec<Font> = FONTS.iter().flat_map(|b| Font::iter(Bytes::new(*b))).collect();
        let book = LazyHash::new(FontBook::from_fonts(&fonts));
        (fonts, book)
    })
}

impl Prepared {
    /// Lays out the pages and writes the PDF.
    pub fn render(self) -> Result<Vec<u8>, Error> {
        let (fonts, book) = fonts();
        let doc = Doc {
            library: LazyHash::new(Library::default()),
            book: book.clone(),
            fonts: fonts.clone(),
            main: Source::new(file_id("/note.typ"), self.src),
            files: self.files,
            today: self.today,
        };
        let paged: PagedDocument = typst::compile(&doc).output.map_err(|errs| {
            Error::Layout(errs.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.to_string()).collect::<Vec<_>>().join("; "))
        })?;
        typst_pdf::pdf(&paged, &typst_pdf::PdfOptions::default()).map_err(|errs| Error::Layout(errs.iter().map(|d| d.message.to_string()).collect::<Vec<_>>().join("; ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_a_note_is_never_markup() {
        assert_eq!(lit(r#"a "b" \ #c $d"#), r#""a \"b\" \\ #c $d""#);
        let md = markdown("# H\n\nText with #tag, $x$, *emph* and `code`.", 0, &HashMap::new());
        assert!(md.contains("#heading(level: 1)["), "{md}");
        assert!(md.contains("#\"Text with #tag, $x$, \""), "{md}");
        assert!(md.contains("#emph[#\"emph\"]"), "{md}");
        assert!(md.contains("#raw(\"code\")"), "{md}");
    }

    #[test]
    fn done_notes_go_and_the_toc_splits_the_body() {
        assert_eq!(without_done_notes("- [x] a\n  done: 2026-12-12 10:00 — ok\n- b\n  done: keep"), "- [x] a\n- b\n  done: keep");
        let (parts, toc) = split_toc("a\n[[_TOC_]]\nb\n```\n[[_TOC_]]\n```\n");
        assert!(toc);
        assert_eq!(parts.len(), 2);
        assert!(parts[1].contains("[[_TOC_]]"));
    }

    #[test]
    fn a_web_address_in_the_text_is_a_link() {
        assert_eq!(with_links("see https://a.org/x?y=1, then"), r##"#"see "#link("https://a.org/x?y=1")#", then""##);
        assert_eq!(with_links("no link"), r##"#"no link""##);
        let md = markdown("[https://a.org](https://a.org)", 0, &HashMap::new());
        assert_eq!(md.matches("#link(").count(), 1, "{md}");
    }

    #[test]
    fn the_date_of_a_time() {
        assert_eq!(ymd(0), (1970, 1, 1));
        assert_eq!(ymd(1_797_120_607_323), (2026, 12, 13));
    }
}
