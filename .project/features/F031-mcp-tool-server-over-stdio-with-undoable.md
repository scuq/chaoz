---
id: F031
title: Sync of the app and the command-line tool with the server
status: planned
phase: P03
tags: [app, cli, sync]
decisions: [ADR-026, ADR-028, ADR-029, ADR-031]
files: []
---

## Goal
A user signs in on each device, and the notes sync in the background with no action (principle 8). F031 is the side of the app and the command-line tool. The server side is F038.

## Requirements
- Settings > Account: the server address and Sign In through the browser. The token stays in the Keychain. `chaoz login` does the same for the command-line tool.
- The app uploads after changes and downloads on a message of the live channel, in the background, inside the budgets of principle 1.
- A second Mac signs in and gets all notes. Both edit offline and online and get the same state.
- The status line shows the sync state only when it fails or waits long.
- Sign Out keeps or removes the local notes, as the user selects.
- Test: two app stores and one test server. Edits on both sides with the network off, then on, give the same state on both.
- The client sends the batches of F028 for each note with a change of its own, and the personal batch. It keeps one version for each direction. After a refused batch it takes the changes back (take_back) and shows the note as read-only.

## Acceptance
