//! F095: a note with each kind of Markdown, and an outline, become a PDF.
use chaoz_core::{ItemId, Position::LastIn, State, Store};

const NOTE: &str = "Release checklist for the \"server\" #work #ops
#work/chaoz #release

[[_TOC_]]

## Problem

The server needs a **release** with *care*, ~~no haste~~ and `cargo build`. A link to [the docs](https://example.org/docs?a=1&b=2) and a note: #not-a-heading, $5, 50% * 2, <tag>, @user, [brackets], a \\ backslash.

- [ ] build the image
- [x] write the notes
  done: 2026-12-12 14:03 — hidden in the PDF
- plain bullet
  - nested bullet
    1. first
    2. second

> A quote that runs over more than one line, so that the bar on the left shows how long it is.

## Steps

1. Bump the versions.
2. Push main.
3. Deploy to omni.

| Part | Version | Notes |
|:-----|:-------:|------:|
| server | 0.3.12 | live |
| core | 0.3.7 | `pdf` |

```rust
fn main() {
    println!(\"hello #{}\", 1); // $x
}
```

---

### Details

![missing](att:0000000000000000000000000000000000000000000000000000000000000000)

Long text: Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.
";

fn pdf(s: &Store, note: ItemId) -> Vec<u8> {
    chaoz_pdf::note_pdf(s, note, &mut |h| s.attachment_bytes(h).ok().flatten(), 1_797_120_607_323).unwrap()
}

#[test]
fn a_text_note_and_an_outline_become_a_pdf() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("s.db")).unwrap();
    let text = s.create(LastIn(ItemId::ROOT), NOTE).unwrap();
    let png: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 218, 99, 252, 207, 192, 240, 31, 0, 5, 5, 2, 0, 95, 200, 241, 210, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];
    let att = s.put_attachment(png).unwrap();
    let mut long = format!("{NOTE}\n![dot](att:{})\n", att.hash);
    for i in 0..6 {
        long.push_str(&format!("\n## Part {i}\n\n{}\n", "More text for the pages. ".repeat(60)));
    }
    s.save_text(text, chaoz_core::TextChange::Replace(&long)).unwrap();
    let outline = s.create(LastIn(ItemId::ROOT), "Packing #travel").unwrap();
    let a = s.create(LastIn(outline), "Clothes").unwrap();
    let b = s.create(LastIn(a), "shirts **3**").unwrap();
    s.set_state(b, State::Done).unwrap();
    let c = s.create(LastIn(a), "socks").unwrap();
    s.set_state(c, State::Open).unwrap();
    s.create(LastIn(outline), "Passport, see https://example.org").unwrap();

    let src = chaoz_pdf::source(&s, text, &[(att.hash.clone(), true)].into(), "2026-12-13").unwrap();
    assert!(src.contains(&format!("#cz-image(\"/att/{}\")", att.hash)), "{src}");
    assert!(src.contains("[image: missing]"));
    assert!(!src.contains("hidden in the PDF"), "a done note stays out");

    for (name, note) in [("text", text), ("outline", outline)] {
        let bytes = pdf(&s, note);
        assert!(bytes.starts_with(b"%PDF-"), "{name}");
        if let Ok(out) = std::env::var("CHAOZ_PDF_OUT") {
            std::fs::write(format!("{out}/{name}.pdf"), &bytes).unwrap();
        }
    }
}
