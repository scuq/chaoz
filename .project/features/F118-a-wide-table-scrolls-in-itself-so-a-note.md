---
id: F118
title: A wide table scrolls in itself, so a note is never wider than the screen
status: done
phase: P05
tags: [editor, ios, web]
decisions: []
files: [web/app/src/editor.css, web/app/test/e2e.mjs]
---

## Goal
A note on the phone is as wide as the screen and has no side scrolling. A Markdown table wider than the screen scrolls inside its own box. Before, the flex item .cm-content took the min-content width of the table, so the whole note scrolled sideways.

## Requirements

## Acceptance
Met on 2026-12-30: an e2e step in Chrome, Firefox and WebKit at 393 pt, the width of an iPhone, opens a note with a four-column table of long words; the note scroller is not wider than the screen and the table scrolls in its own box. Without the fix the step fails in all three. On the iOS editor page in WebKit, a five-column table made the note 697 pt wide on a 393 pt screen before the fix and 393 pt after it.
