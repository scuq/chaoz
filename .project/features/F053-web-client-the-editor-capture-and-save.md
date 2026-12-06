---
id: F053
title: Web client: the editor, capture, and save
status: done
phase: P04
tags: [web, editor]
decisions: [ADR-034, ADR-014, ADR-006]
files: [web/app/src/lib/editor.js, web/app/src/lib/styler.js, web/app/src/lib/saver.js, web/app/src/editor.css, web/app/src/NoteView.svelte, web/app/src/App.svelte, web/app/test/, server/src/client.rs]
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
Met on 2026-12-06, with the open points at the end.
- The editor is CodeMirror 6 (web/app/src/lib/editor.js). web/app/src/lib/styler.js is the styler of the app in JavaScript: the same rules for one line as MarkdownStyler.swift, and the list of the fence lines, which follows each edit. web/app/test/styler.test.mjs has the cases of StylerTests.swift. The editor styles each line when it draws it. The Markdown language of CodeMirror is not in the client: the script of the page is 340 KB, against 512 KB in the spike.
- web/app/src/editor.css has the type scale, the fonts, and the colors of the app (F022, ADR-018): headings at 1.9, 1.5, 1.25, and 1.1 of the text size in Blood Red, the space above them, the mono font for code and tasks, tags as pills, and the quiet color for the Markdown characters. The tests check the look in each browser.
- Alt+N, or the button with the plus sign, makes a note with no question and puts the cursor in it. A browser keeps Cmd+N and Ctrl+N. Each change goes to the worker as one splice, in order (web/app/src/lib/saver.js), and the list shows the new title after 0.4 s. The worker does the index work of the core after two seconds with no change (ADR-013).
- Alt+H, or the button in the header of the note, hides the Markdown characters outside the lines of the selection (ADR-014), with the correction of the cursor for Up and Down. The option stays in the browser. Down moved the x of the cursor by 4.4 px at most in Chrome and Firefox and 5.0 px in WebKit, over 50 rows with headings.
- An image of an attachment shows under its line, from its file on OPFS. A pasted or dropped file becomes an attachment (F051), and its address goes into the text: an image as an image, an other file as a link.
- A tab that does not own the store edits through the owner. The text of one tab shows in an other tab that has the same note. If a splice fails, because the tab with the store went away, the saver sends the full text once, which is safe to send twice. The test types during the close of the owner: the store has each character.
- The editor adds one style element to the page. The server puts a new value into the page and into the style rule of the policy with each answer, and the policy of each other file did not change (server/src/client.rs, server/tests/client.rs).
- web/app/test/e2e.mjs passes in Chrome 151, Firefox 159, and the WebKit 27.2 of Playwright with the new steps. web/app/test/bench-editor.mjs is in web/app/test.sh and fails on a broken budget. Results on the note of 100,904 words, the worst of 6 for an open and the p99 of 200 for a key, in ms for Chrome, Firefox, WebKit: open at the start, first frame with styles 10.5, 10.0, 20.0. Open in the middle 13.3, 14.0, 24.0 (budget 50). A key in the paragraph of 2,000 words 2.7, 2.0, 4.0. Down 1.3, 1.0, 2.0 (budget 16). With hidden characters the values are the same within 1 ms, but 21.0 for the open in the middle in Firefox. The app has 15.2 ms for the key in that paragraph.
- Open: the commands of the editor, Return in lists, and tables as tables are in F056. Two tabs that type in the same note at the same moment can lose keys of one. In Firefox the store had the 200 fast keys 1.6 s after the last key, because a save in a note of 100,000 words is slow there (F052). Safari itself is not in the automatic tests.
