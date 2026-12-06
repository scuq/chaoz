---
id: F031
title: Sync of the app and the command-line tool with the server
status: done
phase: P03
tags: [app, cli, sync]
decisions: [ADR-026, ADR-028, ADR-029, ADR-031]
files: [Cargo.toml, core/src/peer.rs, core/src/store.rs, core/src/error.rs, core/src/lib.rs, sync/, cli/Cargo.toml, cli/src/main.rs, ffi/Cargo.toml, ffi/src/lib.rs, app/Chaoz/Sources/ChaozApp/Sync.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, app/Chaoz/Sources/ChaozApp/StatusLine.swift, app/Chaoz/Bundle/Chaoz.entitlements, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, app/ChaozEditor/Sources/ChaozEditor/TextKit2Editor.swift, app/Chaoz/Tests/ChaozAppTests/NoteListTests.swift, server/src/sync.rs, README.md]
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
The crate sync/ (chaoz-sync) signs a device in with the OAuth code flow, PKCE, and a loopback address, keeps the sign-in in the macOS Keychain (or a file), refreshes tokens, and syncs a store in three steps: push of the own batches of each changed note and the personal batch, fetch, and apply. The store keeps the versions of both directions for each server (core peers table). A refusal for a missing right takes the changes back (take_back) and marks the note read-only; the core then refuses local writes to it. Other refusals wait for the next sync. chaoz login, sync, sync --watch, and logout use it. The app has Settings > Account with the server address, Sign In through the browser, and Sign Out that keeps or removes the notes; it syncs 2 s after an edit, on each message of the live channel, and every 5 minutes; it merges on the main thread after the open edits are saved; the status line shows Read-only and a sync problem only after 30 s; the editor of a read-only note is not editable. The app has the network entitlements. sync/tests/client.rs: two devices sign in through a browser against a test server, sync, edit offline on both sides, sync again, and get the same notes; the live channel tells the other device; a refused change of a second user goes back and the note is read-only; Sign Out with removal empties the store and the keychain. Swift tests cover the status line note and the editable switch. Not tested: the app against a real server in a GUI session.
