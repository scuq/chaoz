---
id: F006
title: Editor protocol and TextKit 2 adapter with lazy Markdown styling
status: planned
phase: P01
tags: [app, editor]
decisions: [ADR-006]
files: [app/]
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

## Acceptance
- The test suite of the protocol passes against the TextKit 2 adapter.
- The editor benchmarks of phase 1 pass.
- A test compares the styler and the Markdown parser of the core on the same documents.
