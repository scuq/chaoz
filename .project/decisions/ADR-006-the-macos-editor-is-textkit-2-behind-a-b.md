---
id: ADR-006
title: The macOS editor is TextKit 2 behind a boundary that a different engine can replace
status: superseded
date: 2026-12-04
tags: [app, editor, macos]
superseded_by: ADR-041
files: [docs/principles.md]
---

## Context
ADR-005 selected TextKit 2 with lazy styling of each paragraph. Two tests failed: typing in a paragraph of more than about 2,000 words, and opening a note at a match in the middle (about 80 ms).
The failure in long paragraphs is a limit of the layout of macOS: each engine that was tested failed, also with no styles. Only a text engine of our own can remove it, and that engine must also do input methods, text from right to left, selection, spelling, dictation, and VoiceOver.
On 2026-12-04 the owner decided to keep TextKit 2 and to keep the editor behind a boundary, so that a different engine can replace it.
A second spike on the same day tested three ways to open the note of 101,673 words at 25%, 50%, and 90% of its length.
scrollRangeToVisible took 7 ms to 16 ms, but the target was not on the screen.
relocateViewport showed the target, but took 25 ms to 67 ms and styled up to 4,267 paragraphs.
enumerateTextLayoutFragments with ensuresLayout from the target, then a scroll to the frame of that fragment: open and jump together took 14 ms to 23 ms, the target was on the screen, and about 55 paragraphs were styled. Typing after the jump took 2.3 ms at most.
All other results of ADR-005 stay valid.

## Decision
This decision replaces ADR-005 and keeps all of its decision, with these additions.
The macOS editor is NSTextView with TextKit 2, with lazy styling of each paragraph through NSTextContentStorageDelegate.
The editor is behind a boundary: one Swift protocol. The rest of the app uses only this protocol to open a text at a location, get the changed text for the save, read and set the selection, run editor commands, and set the theme and the reading settings.
No code outside the editor uses NSTextView, TextKit, or NSAttributedString of the editor.
The styler gives styled runs as ranges with a style name, not as attributes of AppKit. The TextKit 2 adapter maps the style names to fonts and colors. Thus a different engine can use the same styler.
One test suite runs against the protocol: the behaviour tests and the benchmarks of principle 1 for the editor. A new engine must pass it before it replaces TextKit 2.
To open a note at a location, the editor lays out the fragment at the target with ensuresLayout and scrolls to its frame. It does not use scrollRangeToVisible or relocateViewport for this.

## Consequences
Open, open at a match, and typing in normal paragraphs are inside the budgets.
The typing budget of 16 ms holds for paragraphs up to about 2,000 words. If the trial of phase 1 shows that long paragraphs are a problem, a custom engine for the editor is a new decision, and it replaces only the code behind the protocol.
The protocol costs a small amount of code in phase 1, and the editor commands must go through it from the start.
The benchmarks of phase 1 for the editor include: open a note of 100,000 words at its start and at a location in the middle, and type in the middle of a paragraph of 2,000 words.
The Swift styler and the Markdown parser of the core can disagree. A test compares the two on the same documents.
The option to hide the Markdown characters still needs its own spike.
