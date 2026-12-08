---
id: F078
title: Softer dark text and the font Atkinson Hyperlegible Next for notes
status: done
phase: P02
tags: [editor, app, web, theme]
decisions: [ADR-043]
files: [app/Chaoz/Resources/Fonts/, web/app/src/app.css, web/app/src/lib/settings.js, web/app/test/settings.test.mjs, web/app/test/e2e.mjs, web/app/scripts/build-mac-editor.mjs, app/ChaozEditor/Sources/ChaozEditor/WebEditor/index.html, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, app/ChaozEditor/Tests/ChaozEditorTests/WebEditorNativeTests.swift, app/Chaoz/Sources/ChaozApp/Noir.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, README.md, .claude/skills/codemirror-editor/SKILL.md]
---

## Goal
Notes are easier to read, above all in the dark theme: softer text and a font made for legibility.

## Requirements
- Midnight text is #D4D4D4 in app.css, Noir.swift and EditorTheme.dark (ADR-043).
- A font choice Atkinson Hyperlegible (key atkinson) with the stack "Atkinson Hyperlegible Next", system-ui, sans-serif; the default in the Mac app and in the web client. A saved choice stays.
- The two variable fonts and their OFL are in app/Chaoz/Resources/Fonts; the page of the Mac app and the web client load them with @font-face.

## Acceptance
Met on 2026-12-09: the Midnight text is #D4D4D4 in app.css, Noir.swift and EditorTheme.dark (e2e reads rgb(212, 212, 212) in the dark scheme); Atkinson Hyperlegible Next is the default font of the text in the Mac app and the web client (e2e), and a saved font stays (settings.test.mjs); WebEditorNativeTests set each of the four fonts in a WKWebView, find it on the editor, and find the Atkinson font file loaded, with the task box centered; web/app/test.sh, cargo test and the Swift tests pass.
