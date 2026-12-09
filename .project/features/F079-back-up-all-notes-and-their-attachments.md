---
id: F079
title: Back up all notes and their attachments as one zip file, in the Mac app and the web client
status: done
phase: P03
tags: [app, web, core, cli]
decisions: []
files: [core/src/backup.rs, core/src/lib.rs, core/Cargo.toml, ffi/src/lib.rs, cli/src/main.rs, web/app/core/src/lib.rs, web/app/src/worker.js, web/app/src/lib/export.js, web/app/src/App.svelte, web/app/src/SettingsDialog.svelte, web/app/test/e2e.mjs, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/ChaozCore/Tests/ChaozCoreTests/ChaozCoreTests.swift, README.md]
---

## Goal
A user can keep a copy of all notes outside chaoz, readable by other Markdown apps, with one command in each client.

## Requirements
- The core writes the zip (core/src/backup.rs), so the Mac app, the web client and the command-line tool make the same file.
- The zip has notes/ and archive/ with one Markdown file for each note (an outline as a nested list), attachments/<hash>.<ext> with the links of the notes pointing to them, and chaoz-backup.json with the id, file, title, tags, flags, and times of each note. The trash is not in it.
- An attachment with no bytes on the device is counted as missing, and the client says so.
- Mac: File › Back Up All Notes… with a save panel; the file appears only when it is complete. Web: Settings › Back Up All Notes and the palette command, as a download. CLI: chaoz backup FILE.
- Stored entries, no library: the zip is valid for unzip and the Archive Utility of macOS.

## Acceptance
Met on 2026-12-09: core backup tests read the zip with the zip crate (notes, archive, no trash, the outline as a list, the image with a rewritten link, the index with tags and missing attachments, an empty store); unzip -t and ditto accept a zip of chaoz backup; the Swift test writes a backup through the FFI with no .part file left; the e2e step downloads the zip from the palette in Chrome, Firefox and WebKit with a note, the index and an image; web/app/test.sh, cargo test and the Swift tests pass.
