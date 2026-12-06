---
id: F047
title: Spike: CodeMirror 6 as the editor of a web client
status: done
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
Met on 2026-12-06, with open points. The result: CodeMirror 6 keeps the editor budgets on the note of 100,904 words, also in the paragraph of 2,000 words.
- Measured with real key events in Chrome 151, Firefox 159, and the WebKit 27.2 of Playwright, with a proportional font and wrapped lines. "Work" is the time from the key event to the end of the update and its layout. Values with the hidden characters on; off is the same within 1 ms.
- Open, first frame, median: at the start 11.0, 11.0, 21.8 ms. In the middle 10.2, 10.1, 9.9 ms. At 90% 10.5, 10.5, 12.3 ms. The target was on the screen each time. The editor draws 15 to 27 lines.
- The styles come later than the text. The parser of CodeMirror starts at the start of the note and works when the thread is idle: styles on the screen after 120 to 146 ms in Chrome, 110 to 361 ms in Firefox, 518 to 547 ms in WebKit. With the parse before the first frame, the first frame has the styles: in the middle 18.8, 24.2, 21.1 ms, at 90% 28.5, 39.5, 29.6 ms (parse of 16 to 36 ms). That is inside the budget of 50 ms, but the time grows with the position in the note. A styler for each paragraph with an index of the code fences, as in the app (F006), removes that.
- A key, work p99: in a normal paragraph 2.9, 5.5, 3.7 ms. In the paragraph of 2,000 words 4.4, 5.2, 4.2 ms (the app: 15.2 ms). Down 2.3, 2.9, 3.7 ms. Enter in the middle 5.8, 6.6, 6.0 ms. The budget is 16 ms. The frame followed 8 to 9 ms after the key in Chrome and Firefox, and 16 to 18 ms in WebKit.
- Hidden characters: a replace decoration hides the marks of bold, italic, code, links, and headings outside the line of the cursor, and the text changes only by the typed keys. Down moves the x of the cursor when the new line shows its marks. A second step after the layout puts the cursor back at its x: 6.2 px at most over 49 lines in Chrome, 6.3 px in Firefox, the same as with the option off. In WebKit one line was 72 px off: open.
- The bundle is 512 KB, 177 KB with gzip, because the Markdown language of CodeMirror includes HTML, CSS, and JavaScript. A language from @lezer/markdown only is smaller.
- Safari 27.2 on macOS, later on 2026-12-06 (run-safari.mjs), with the hidden characters on. Safari gives no real key events without remote automation, so the page types with the command insertText, and Down and Enter were not measured. First frame at the start 21.4 ms, in the middle 13.0 ms, at 90% 13.0 ms. Styles after 518 to 546 ms, or with the parse first a first frame with styles after 21.2 ms and 29.5 ms. A key, work p99: 7.3 ms in a normal paragraph and 11.8 ms in the paragraph of 2,000 words. The frame followed 17 to 18 ms after the key.
- Not tested: Safari on iOS, a touch keyboard, input methods, text from right to left, a screen reader, and the editor together with the store in the worker.
- Results: web/spike/bench/results-editor.json. Run: web/spike/README.md.
