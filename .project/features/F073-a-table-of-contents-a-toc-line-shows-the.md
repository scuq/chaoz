---
id: F073
title: A table of contents: a [[_TOC_]] line shows the headings as links, and it folds
status: done
phase: P01
tags: []
decisions: []
files: [web/app/src/lib/toc.js, web/app/src/lib/editor.js, web/app/src/editor.css, web/app/src/lib/preview.js, app/ChaozShared/Sources/ChaozShared/NotePreview.swift, app/Chaoz/Tests/ChaozAppTests/NoteListTests.swift, web/app/test/toc.test.mjs, web/app/test/e2e.mjs, web/app/test.sh, mcp/src/guide.md, README.md]
---

## Goal
A line [[_TOC_]] (the GitLab syntax) in a text note shows a list of the headings of the note outside the line of the cursor. A click on a heading moves the cursor to it. A click on the arrow folds or opens the list; the choice stays for the next notes. The text does not change.

## Requirements

## Acceptance
A line [[_TOC_]] outside the line of the cursor draws as a list of the headings of the note, with the inline styles and without headings in code blocks; a click on a heading moves the cursor to it; the arrow folds and opens the list, and the choice stays in the browser storage; a click next to the links shows the text of the line; the note list leaves the line out in both clients; the text never changes. toc.test.mjs and the e2e step pass in Chrome, Firefox and WebKit.
