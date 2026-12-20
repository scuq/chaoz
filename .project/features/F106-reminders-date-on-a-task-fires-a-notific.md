---
id: F106
title: Reminders: @DATE on a task fires a notification in the Mac app and the web client
status: planned
phase: P03
tags: [core, web, app]
decisions: [ADR-047]
files: [core/src/markdown.rs, core/src/notes.rs, ffi/src/lib.rs, web/app/src/lib/styler.js, app/Chaoz/Sources/ChaozApp/]
---

## Goal
A task can remind the user at a time.

## Requirements
- The core derives the reminders of open tasks: @YYYY-MM-DD or @YYYY-MM-DD HH:MM, local time, 09:00 if no time. FFI and web core give the next reminders.
- Mac app: local notifications (UNUserNotificationCenter), scheduled again after each sync; a click opens the note at the task. A missed reminder shows once at start.
- Web client: a browser notification while a tab is open, after the user allows it.
- Editor: @DATE as a chip, a date picker to set it; a view Reminders or the date in Todo.
- MCP: the guide gives the syntax, so an agent can set a reminder when the user asks.

## Acceptance
