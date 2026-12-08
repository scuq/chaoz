---
id: F071
title: A Font setting for the text, SF Pro by default in the Mac app, and a centered task box
status: done
phase: P02
tags: [editor, app, web]
decisions: []
files: [web/app/src/lib/settings.js, web/app/src/SettingsDialog.svelte, web/app/src/editor.css, web/app/src/OutlineView.svelte, web/app/test/settings.test.mjs, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, app/ChaozEditor/Tests/ChaozEditorTests/WebEditorNativeTests.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, README.md, .claude/skills/codemirror-editor/SKILL.md]
---

## Goal
The text of notes reads well on each system: the Mac app uses the system font (SF Pro) by default, the web client keeps IBM Plex Sans, and both have a Font choice. The task box sits centered on its line.

## Requirements
- A Font setting with IBM Plex Sans, System and Serif: Aa › Font and Settings › Font in the Mac app (default System), Settings › Font in the web client (default IBM Plex Sans). It changes the text of notes and outlines (--note-font), not the rest of the window.
- The task box takes the font size of its line (an input does not inherit it): 0.8em, with its middle 0.3em over the baseline, in each font.

## Acceptance
Met on 2026-12-08: WebEditorNativeTests set each font in a WKWebView and find it on the editor, with the task box 0.8em high and its middle 0.3em over the baseline (0.295 to 0.31); settings.test.mjs covers the font and its CSS value; web/app/test.sh, cargo test and the Swift tests pass.
