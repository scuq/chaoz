---
id: F053
title: Web client: the editor, capture, and save
status: planned
phase: P04
tags: [web, editor]
decisions: [ADR-034, ADR-014, ADR-006]
files: [web/app/]
---

## Goal
The user writes in the web client: a new note with one key, and an editor with Markdown styled while the user types, as in the app. Today the client shows the text of a note and cannot change it (F048).

## Requirements
- The editor is CodeMirror 6 (F047), with the fonts, the type scale, and the colors of the app.
- A styler for each paragraph with an index of the code fences, as in the app (F006), so that the styles are on the first frame at each position of a note of 100,000 words. The Markdown language of CodeMirror with HTML, CSS, and JavaScript is not in the bundle.
- The option to hide the Markdown characters (ADR-014), with the cursor correction for Up and Down, also correct in Safari (F047 found one line 72 px off in WebKit).
- A new note with one key and no decision (principle 2). Each change saves in the worker as a splice, and the list shows it.
- An image from its att: address shows in the text, with no network. Paste and drop of an image make an attachment (F051) and put its address in the text.
- The editor benchmarks of principle 1 run in the browsers with the tests: open a note of 100,000 words at its start and in the middle, and a key in a paragraph of 2,000 words.
- A tab that does not own the store edits through the owner (F050), and a change of the owner during typing loses no text.

## Acceptance
