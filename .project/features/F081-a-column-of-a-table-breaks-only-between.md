---
id: F081
title: A column of a table breaks only between words
status: done
phase: P01
tags: [editor, web, app]
decisions: []
files: [web/app/src/editor.css, web/app/test/e2e.mjs]
---

## Goal
A table in a note reads as in other Markdown apps: a short column such as AUC* or 0.80 is not broken into single characters.

## Requirements
- The cells of the table widget break lines only between words: the overflow-wrap anywhere of the editor lines does not reach them.
- The table is as wide as its text needs, up to the line; a wider table scrolls sideways.

## Acceptance
Met on 2026-12-09: the e2e step draws the table of the reranker note in Chrome, Firefox and WebKit, and the second column (AUC*, 0.94, 0.96) is one line in each row; the cells have overflow-wrap normal, and the table is max-content wide up to the line and scrolls when wider; web/app/test.sh, cargo test and the Swift tests pass.
