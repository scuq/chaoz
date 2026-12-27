---
id: F106
title: Reminders: @DATE on a task fires a notification in the Mac app and the web client
status: done
phase: P03
tags: [core, web, app]
decisions: [ADR-047]
files: [core/src/markdown.rs, core/src/notes.rs, core/src/lib.rs, core/src/peer.rs, core/tests/notes.rs, ffi/src/lib.rs, web/app/core/src/lib.rs, web/app/src/worker.js, web/app/src/App.svelte, web/app/src/SettingsDialog.svelte, web/app/src/lib/reminders.js, web/app/src/lib/styler.js, web/app/src/editor.css, web/app/test/reminders.test.mjs, web/app/test/styler.test.mjs, mcp/src/guide.md, app/ChaozShared/Sources/ChaozShared/Reminders.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Tests/ChaozAppTests/ReminderTests.swift]
---

## Goal
A task can remind the user at a time.

## Requirements
- The core derives the reminders of open tasks into the table reminders: @YYYY-MM-DD or @YYYY-MM-DD HH:MM (or T between), local time, 09:00 if no time; a task line of a text, or an open outline item with the mark in its first line. Done tasks and notes in the trash have none. 'derived' goes to 4. FFI and web core give them (reminders()).
- Mac app: local notifications (UNUserNotificationCenter) for the next 60 reminders, planned again when the list reloads; a click opens the note. A reminder that came by sync for a past time shows once (at most 5, at most 7 days old); the first start shows none of the past.
- Web client: a browser notification while a tab is open, after the user allows it in Settings › Reminders; a reminder missed while no tab was open shows once at the next start (at most 5).
- Editor: @DATE as a chip.
- MCP: the guide gives the syntax.
- Later, not in F106: a date picker, and a view of the coming reminders.

## Acceptance
An open task with @YYYY-MM-DD [HH:MM] has a reminder in the store; a done task, a note in the trash, and a plain item have none (core/tests/notes.rs open_tasks_give_their_reminders, markdown reminders_are_found_on_open_tasks). The Mac app schedules macOS notifications for them, shows a reminder missed by sync once, and a click opens the note (ReminderTests). The web client shows a browser notification while a tab is open after Allow Notifications in Settings (reminders.test.mjs). The editor shows the date as a chip (styler test); the guide gives the syntax.
