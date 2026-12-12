---
id: F090
title: Notes use the full width by default, with a margin that grows with the window
status: done
phase: P03
tags: [app, web, editor]
decisions: []
files: [web/app/src/lib/settings.js, web/app/src/editor.css, web/app/src/OutlineView.svelte, web/app/src/host/mac.js, web/app/test/settings.test.mjs, web/app/test/e2e.mjs, app/Chaoz/Sources/ChaozApp/Settings.swift, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, README.md]
---

## Goal
A note uses the full width of the window by default, with a margin left and right of clamp(24px, 6vw, 96px), in text notes and outlines, in the Mac app and the web client. Settings › Use the full width turns it off for a centered column. The old stored default of 72 characters becomes the full width once; a different width that the user chose stays.

## Requirements

## Acceptance
web/app/test/settings.test.mjs: the default is the full width, a stored 72 of the old settings loads as the full width, 90 stays, and a 72 saved after F090 stays; the CSS values give the margin. e2e.mjs: a line of the note is wider than 72 characters in Chrome, Firefox, and WebKit. ContractTests, WebEditorNativeTests, and WebOutlineTests pass; the picture of the editor shows the full width with the margin.
