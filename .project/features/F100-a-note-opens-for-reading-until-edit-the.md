---
id: F100
title: A note opens for reading until Edit; the watch tracker shows round watch marks and episode progress
status: done
phase: P02
tags: [app, web, editor, design]
decisions: []
files: [web/app/src/lib/readmode.js, web/app/src/lib/editor.js, web/app/src/editor.css, web/app/src/NoteView.svelte, web/app/src/OutlineView.svelte, web/app/src/OutlineCards.svelte, web/app/src/lib/cards.js, web/app/src/SettingsDialog.svelte, web/app/src/App.svelte, web/app/src/host/mac.js, app/ChaozEditor/Sources/ChaozEditor/WebEditor/index.html, app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, web/app/test/e2e.mjs, web/app/test/cards.test.mjs, web/app/test/bench-editor.mjs, web/app/test/bench-outline.mjs, web/app/test/sync.mjs, web/app/test/screenshots.mjs, app/ChaozEditor/Tests/ChaozEditorTests/WebEditorNativeTests.swift, app/ChaozEditor/Tests/ChaozEditorTests/WebOutlineTests.swift, README.md, .claude/skills/codemirror-editor/SKILL.md]
---

## Goal
A note shows clean for reading, and an edit starts only by a click on Edit: no image address, no format bar, no + Tag and no Change cover until then. The watch tracker shows the watch state of a season or a movie as a round mark, with the episodes watched as a progress bar.

## Requirements
- A note opens in the read mode: the Markdown is hidden on each line, an image shows without its address, and the format bar, + Tag, the remove buttons of tags and Change cover do not show. Keys do not change the text.
- A tick of a task box and a click on a watch mark work in the read mode.
- Edit at the top right (the header of the web client, the page of the Mac app) starts the edit mode; Done goes back. A new or empty note opens in the edit mode. A shared note with the role read has no Edit.
- The web client has the setting Read mode (on by default) and a palette command. The e2e, bench and sync tests turn it off.
- Watch marks: watched is a green circle with a check, partly watched is a ring that fills with the share of the episodes, with a progress bar; unwatched is an empty ring, dashed for an announced season.
- The progress comes from the episode items of a season (Episode N, done or open), or from a text such as "4 of 10 watched", "watched 4/10" or "Episode 4 of 10".

## Acceptance
A note opens in the read mode in the web client and the Mac app: the Markdown is hidden on each line, an image line shows no address, and the format bar, + Tag and Change cover do not show; keys do not change the text, a tick of a task or a watch mark does. Edit at the top right starts the edit mode and Done ends it; a new or empty note opens for editing; Settings › Read mode turns it off in the web client. The watch tracker shows a green circle with a check for watched, a ring that fills with a progress bar for partly watched episodes, and an empty ring (dashed for an announced season) for unwatched. Tested by cards.test.mjs, the read mode step of e2e.mjs in Chrome, Firefox and WebKit, and theReadModeTakesNoKeysUntilEdit and the watch tracker test of the Mac editor tests.
