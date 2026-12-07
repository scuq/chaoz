---
id: F066
title: Switch the note editor of the Mac app to the WebEditor
status: done
phase: P01
tags: [editor, app]
decisions: [ADR-041]
files: [app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, app/ChaozEditor/Tests/ChaozEditorTests/WebEditorNativeTests.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, web/app/src/lib/editor.js, web/app/src/editor.css, web/app/src/host/mac.js, web/app/package.json, scripts/build-app.sh, .github/workflows/app.yml, .project/config, README.md, .claude/skills/codemirror-editor/SKILL.md]
---

## Goal
Text notes in the Mac app use the WebEditor by default (ADR-041), with what TextKit 2 did for them: images of attachments, paste and drop of files, and Find in Note. The app builds and tests the page in each build and in CI.

## Requirements
- The app makes the WebEditor at the start, keeps it, and calls it without waiting (waits = false). Without the page, or with CHAOZ_EDITOR_ENGINE=textkit or the default editorEngine=textkit, the app uses TextKit 2.
- An image of an attachment loads from the file of the store over the scheme chaoz-att; attachments that arrive later load again (refreshImages).
- A pasted or dropped file goes to the delegate attach, which keeps it and gives the Markdown.
- Find in Note opens the find panel of the editor (@codemirror/search), also in the web client through find(view, action).
- The page cannot navigate away: a dropped link or file does not replace the editor.
- scripts/build-app.sh, the test command of .project/config, and .github/workflows/app.yml build the page; the tests run ContractTests and WebEditorNativeTests on the web engine too.
- README and the skill codemirror-editor describe the two engines.

## Acceptance
The app uses the WebEditor for text notes by default and keeps TextKit 2 for outline rows and as the fallback. WebEditorNativeTests pass on the web engine: key events, an input method, Edit › Undo, an image from the file of its attachment and again after refreshImages, a pasted file to the delegate, Find in Note, the page that stays on a navigation, a picture. ContractTests pass on both engines. The build of the app, the pmm test command, and CI build the page and run the web engine tests. The full run used CHAOZ_BENCH_SCALE=1.25 for the TextKit 2 key budget, which this Mac breaks also without the change.
