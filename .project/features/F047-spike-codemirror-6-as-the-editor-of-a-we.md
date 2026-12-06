---
id: F047
title: Spike: CodeMirror 6 as the editor of a web client
status: planned
phase: P03
tags: [web, editor, spike]
decisions: [ADR-006, ADR-014]
files: [web/spike/editor/, web/spike/bench/run-editor.mjs, web/spike/bench/results-editor.json]
---

## Goal
Find out if CodeMirror 6 can be the editor of a web client: Markdown styled while you type, hidden Markdown characters (ADR-014), and the editor budgets of principle 1 on a note of 100,000 words with a paragraph of 2,000 words (ADR-006).

## Requirements
- Open the note at its start, in the middle, and at 90%, and measure the time to the first frame and to the styles on the screen.
- Measure a key in a normal paragraph, a key in the paragraph of 2,000 words, Down, and Enter, with real key events, with the hidden characters off and on.
- Hide the marks of bold, italic, code, links, and headings outside the line of the cursor. The text changes only by the typed keys. Up and Down keep the x of the cursor.
- Run in Chrome, Firefox, and WebKit.

## Acceptance
