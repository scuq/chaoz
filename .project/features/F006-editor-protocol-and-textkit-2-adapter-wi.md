---
id: F006
title: Editor protocol and TextKit 2 adapter with lazy Markdown styling
status: done
phase: P01
tags: [app, editor]
decisions: [ADR-006]
files: [app/ChaozEditor/, core/src/markdown.rs, core/src/lib.rs, core/Cargo.toml, ffi/src/lib.rs, Cargo.lock, README.md, .project/config]
---

## Goal
The notepad editor styles Markdown while the user types, inside the budgets, behind a protocol that a different engine can replace (ADR-006).

## Requirements
- One Swift protocol for the editor: open a text at a location, get the changed text for the save, selection, editor commands, theme, and reading settings.
- A styler that gives styled runs with style names, independent of AppKit.
- The TextKit 2 adapter styles each paragraph through NSTextContentStorageDelegate, with an index of the code fence lines.
- Open at a location: layout of the target fragment with ensuresLayout, then a scroll to its frame.
- No code outside the editor uses NSTextView, TextKit, or NSAttributedString of the editor.
- For the outliner of phase 2 (ADR-008): many small editor instances can be open at the same time, and an instance reports to its owner when the cursor leaves at the top or the bottom edge (with its horizontal position), and when the user presses Return, Backspace at the start, Tab, Shift-Tab, or Escape. The owner decides what these keys do.
- Benchmarks of the editor against the protocol (ADR-006), on the reference Mac of F005: open a note of 100,000 words at its start and at a location in the middle, and type in the middle of a paragraph of 2,000 words. A broken budget fails the build.

## Acceptance
- The protocol suite (ContractTests, 8 tests) passes against TextKit2Editor: splices rebuild the text as the core saves it, commands and undo, keys for the owner, edges with x and placeCaret, styles with code fences that open and close, open at a location, theme and reading settings, and 300 small editors at about 3 ms each.
- Editor benchmarks in release on the reference Mac on 2026-12-04, three runs: open a note of 100,000 words at its start p99 20 to 30 ms of 50; in the middle p99 23 to 26 ms of 50, with the target on the screen; key press in the middle of a paragraph of 2,000 words median 14.5 ms, p99 15.6 to 16.0 ms of 16. CHAOZ_BENCH_SCALE=0.01 makes each benchmark fail.
- AgreementTests compare the styler with markdown_spans of the core (pulldown-cmark, new in core/src/markdown.rs) on a handwritten document and a generated note of 20,000 words: the same inline ranges and the same heading, list, task, quote, and code lines.
- The margin of the typing benchmark is small. Of a key press, about 8 ms is layout and display by TextKit, and the styles add about 6 ms. Colors as rendering attributes of TextKit 2 made a key press 36 ms, so the colors stay in the paragraph. Open at a location needs one layout pass before the jump, or the scroll stops at the end of the old text.
