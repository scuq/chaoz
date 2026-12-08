---
id: F072
title: More readable text by default: 16 points, line height 1.5, a title line, and Reset Text to Defaults
status: done
phase: P02
tags: [editor, app, web]
decisions: []
files: [web/app/src/lib/editor.js, web/app/src/editor.css, web/app/src/NoteView.svelte, web/app/src/host/mac.js, web/app/src/lib/settings.js, web/app/src/SettingsDialog.svelte, web/app/test/settings.test.mjs, app/Chaoz/Sources/ChaozApp/Settings.swift, README.md]
---

## Goal
Notes read well without a change of the settings: a larger font and more space by default, and the first line shows as the title of the note.

## Requirements
- The defaults of both clients: 16 points (px), line height 1.5, a column of 72 characters; 0.5em under each line.
- The first line of a text note is its title (cz-line-title: 1.4em, bold), unless it is empty or a heading; not in the rows of an outline.
- Settings has Reset Text to Defaults in both clients: the font, its size, the line height, and the width go back to the defaults; the theme and the keys stay. Saved settings stay until the user resets them.

## Acceptance
Met on 2026-12-08: both clients default to 16 px, line height 1.5 and 72 characters; a text note shows its first line as a bold title (checked in a picture of the Mac page in WebKit; ContractTests take the x of the bottom edge from the last line, because the title is larger); both settings have Reset Text to Defaults; web/app/test.sh in Chrome, Firefox and WebKit, cargo test and the Swift tests pass.
