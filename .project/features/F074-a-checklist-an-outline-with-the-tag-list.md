---
id: F074
title: A checklist: an outline with the tag #list shows the done items under the open ones, adds new items as tasks, and has Uncheck All
status: done
phase: P02
tags: []
decisions: []
files: [web/app/src/lib/outline.js, web/app/src/OutlineView.svelte, web/app/src/lib/outlinekeys.js, app/Chaoz/Sources/ChaozApp/MainMenu.swift, web/app/test/outline.test.mjs, web/app/test/e2e.mjs, mcp/src/guide.md, README.md]
---

## Goal
A shared shopping list: an outline with the tag #list in its title is a checklist. Its done items show under the open ones of each level, but the order in the store does not change, so an item ticked open again goes back to its place, and two people who tick at the same time make no conflict of order. New items are open tasks. Make Checklist or Outline adds or removes the tag; Uncheck All Items opens each item. Both clients and an AI agent use the same tag, so no new note type is needed.

## Requirements

## Acceptance
An outline with the tag #list shows the done items of each level under the open ones, and the order in the store stays the same; a ticked item that opens again is back at its place; a tick keeps the selection at the same row; Return and a split add open tasks; Make Checklist or Outline adds the tag and makes each plain item a task, or removes the tag, as one undo step; Uncheck All Items opens each done item. The palette of the web client and the Outline menu of the Mac app have both commands. outline.test.mjs and the e2e step pass in Chrome, Firefox and WebKit.
