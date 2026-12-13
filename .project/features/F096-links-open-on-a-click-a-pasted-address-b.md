---
id: F096
title: Links open on a click, a pasted address becomes a short link, and a format bar
status: done
phase: P02
tags: [web, app, editor]
decisions: []
files: [web/app/src/lib/links.js, web/app/src/lib/formatbar.js, web/app/src/lib/editor.js, web/app/src/editor.css, web/app/src/NoteView.svelte, web/app/src/App.svelte, web/app/src/SettingsDialog.svelte, web/app/src/host/mac.js, web/app/test/links.test.mjs, web/app/test/e2e.mjs, web/app/test.sh, app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, README.md]
---

## Goal
A link in a note opens on a click when the Markdown is hidden, and the pencil edits it; a long address shows short; a paste of an address makes a link with a short text; a bar at the bottom of a text note gives the common Markdown commands.

## Requirements

## Acceptance
With hidden Markdown a click on the text of a link opens it (window.open in the web client, NSWorkspace in the Mac app through the message open, only http, https and mailto), the pencil selects the address, a long address of a link on the line of the cursor shows as (…), and a bare long address shows short; with the Markdown shown Cmd-click opens. A paste of an address makes [short text](address), or the selected text as the text, not in an address or in code (links.test.mjs, e2e.mjs in Chrome, Firefox, WebKit). The format bar at the bottom runs heading levels, task, list, bold, italic, strikethrough, code, link, quote, table, image; View › Show Format Bar, Settings and the palette turn it off (e2e.mjs).
