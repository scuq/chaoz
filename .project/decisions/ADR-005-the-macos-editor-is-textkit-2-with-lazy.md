---
id: ADR-005
title: The macOS editor is TextKit 2 with lazy styling of each paragraph
status: superseded
date: 2026-12-04
tags: [app, editor, macos]
superseded_by: ADR-006
files: [docs/principles.md]
---

## Context
The editor must style Markdown while the user types (principle 6) and stay inside the budgets of principle 1: open an item of 100,000 words in 50 ms, and show a character 16 ms after the key press.
Bear wrote its own text engine to open a note of 94,000 words in 55 ms. The open question in docs/principles.md was whether the text system of macOS is sufficient.
A spike on 2026-12-04 tested NSTextView on macOS 27.2 on an Apple silicon Mac, with a note of 101,673 words (703 kB, 4,419 lines) with headings, lists, task lists, code blocks, quotes, bold, italic, code, links, and tags.
The times are from the start of the change until the window is drawn, without the event dispatch and the compositor.
A: TextKit 2, where NSTextContentStorageDelegate styles each paragraph when TextKit 2 lays it out: first screen drawn in 28 ms to 38 ms, with 138 of 4,419 paragraphs styled.
B: TextKit 2, with all text styled in the text storage at open: 87 ms to 94 ms. C: TextKit 1 with non-contiguous layout and all text styled: 91 ms to 93 ms.
Typing in a normal paragraph: A median 1.7 ms, p99 7.1 ms. At the end of the note: A median 0.8 ms. A typed code fence that changes the style of the rest of the note: A 4.8 ms to 7.7 ms, B and C up to 36 ms.
Typing in the middle of a long paragraph costs time in proportion to the length of the paragraph, in each engine: A 13 ms (p99 15 ms) at 2,000 words, 56 ms at 10,000 words. Without styles it was 22 ms at 10,000 words. The style scan itself took 0.36 ms for 10,000 words. Typing near the start of the paragraph was fast (2.7 ms).
Opening the note at a location in the middle took 46 ms to 54 ms more with styles, and 20 ms to 30 ms without styles.
The spike did not test hidden Markdown characters, undo, input methods, or VoiceOver.

## Decision
The macOS editor is NSTextView with TextKit 2.
The text storage holds the plain Markdown text. NSTextContentStorageDelegate styles a paragraph when TextKit 2 needs it, so the time to open does not depend on the length of the note.
The styler is Swift code in the app, and it scans one paragraph at a time. It uses a small index of the code fence lines to know if a paragraph is in a code block.
A change to the fence lines makes TextKit 2 build the paragraph elements again from the change to the end. TextKit 2 does that only for the paragraphs that it lays out.
The styler is for the display only. The Markdown parser of the core is the truth for structure, such as named subitems (ADR-002) and tasks.
TextKit 1 and a custom text engine are not used now.

## Consequences
Open and typing are inside the budgets for normal notes, with no text engine of our own.
The typing budget of 16 ms holds for paragraphs up to about 2,000 words. A longer paragraph, such as a pasted log on one line, is slower. That is a limit of the layout of macOS, not of the styler.
The typing benchmark of phase 1 uses a note of 100,000 words that contains a paragraph of 2,000 words, and it types in the middle of that paragraph.
Opening a note at a search match in the middle is about 80 ms, which is more than the open budget. Phase 1 must make this faster, for example by layout that starts at the match.
The Swift styler and the Markdown parser of the core can disagree. A test compares the two on the same documents.
The option to hide the Markdown characters needs its own spike.
If long paragraphs or the open at a match cannot meet the budgets, a custom text engine for long paragraphs is the next option. That is a new decision.
