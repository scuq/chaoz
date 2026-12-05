---
id: F026
title: Status line with the mode, as in vi
status: done
phase: P01
tags: [app, design, outliner]
decisions: [ADR-020, ADR-014]
files: [app/Chaoz/Sources/ChaozApp/StatusLine.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Tests/ChaozAppTests/NoteListTests.swift, README.md]
---

## Goal
The bottom of the editor always says which mode the keys are in, as vi does with -- INSERT --, so the owner knows what a key will do.

## Requirements
- A status line of one row under the editor, in the panel color with secondary text (ADR-018).
- Left: the mode, from the view that has the keyboard: NOTE (the text of a note), OUTLINE · COMMAND (the command mode of ADR-020), OUTLINE · EDIT (the text of an outline item). The label is dim when the keys are in the sidebar, the note list, or the search.
- Right: the view settings that change what a key or the screen shows: Markdown shown or hidden (ADR-014), Done items hidden (F016).
- The line changes at once with the focus and with the settings. New modes (for example raw against rendered Markdown) add a label here.

## Acceptance
A status line at the bottom of the editor names the key mode like vi: -- NOTE --, -- OUTLINE · COMMAND -- or -- OUTLINE · EDIT --, and on the right whether Markdown and done items are hidden. It follows the first responder and the settings at once. StatusLineTests passes; the full tests pass.
