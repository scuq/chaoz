---
id: F099
title: Lexend as the default font of notes, with a plain zero; Atkinson stays a choice
status: done
phase: P02
tags: [app, web, design, pdf]
decisions: [ADR-045]
files: [app/Chaoz/Resources/Fonts/Lexend-Variable.ttf, app/Chaoz/Resources/Fonts/OFL-Lexend.txt, web/app/src/lib/settings.js, web/app/src/app.css, web/app/src/lib/editor.js, app/ChaozEditor/Sources/ChaozEditor/WebEditor/index.html, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, pdf/src/lib.rs, web/app/test/settings.test.mjs, web/app/test/e2e.mjs, web/app/test/bench-editor.mjs, app/ChaozEditor/Tests/ChaozEditorTests/WebEditorNativeTests.swift, app/Chaoz/Tests/ChaozAppTests/GlobalKeyTests.swift, README.md, .claude/skills/codemirror-editor/SKILL.md]
---

## Goal
The text of notes and outlines shows a plain zero: Lexend is the default font in the Mac app, the web client and the PDF export, and Atkinson Hyperlegible Next stays a choice (ADR-045).

## Requirements
- Lexend (OFL, variable 100 to 900) in app/Chaoz/Resources/Fonts, loaded by the web client, the page of the Mac editor and the PDF.
- A font choice Lexend (key lexend), first in the list and the default of both clients; Atkinson Hyperlegible, IBM Plex Sans, System and Serif stay.
- The stored old default Atkinson (settings version below 3) becomes Lexend once; a later choice stays.
- In the PDF an emphasis leans word by word, because Lexend has no italic.

## Acceptance
Met on 2026-12-13:
- Lexend is the default font of notes and outlines: the web client (settings.test.mjs; e2e reads Lexend on the editor in Chrome, Firefox and WebKit), the Mac page (WebEditorNativeTests set each of the five fonts in a WKWebView and find the Lexend and Atkinson files loaded, the task box still centered) and the PDF (embedded Lexend-Regular, plain zeros; an emphasis leans).
- A stored old default Atkinson (settings version below 3) becomes Lexend once in both clients; plex stays; Atkinson chosen after the update stays (settings.test.mjs, GlobalKeyTests).
- Up and Down with hidden Markdown take the x of the cursor on its side at a wrap point; the benchmark starts inside a row, and Down keeps the x within 7 px over 51 rows in the three browsers.
- Checked on the staged change alone in a clean worktree (unit tests, pdf, e2e, editor benchmarks); the full suites passed in the shared tree except a Watch Tracker test of unrelated work in progress.
