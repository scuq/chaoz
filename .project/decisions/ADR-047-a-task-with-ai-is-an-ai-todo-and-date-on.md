---
id: ADR-047
title: A task with @ai is an AI todo, and @DATE on a task is a reminder
status: accepted
date: 2026-12-21
tags: [core, web, app, mcp]
superseded_by:
files: []
---

## Context
Agents write tasks into notes, and they mix with the tasks of the user in the Todo filter. The user also wants reminders on tasks. A task is plain text (ADR-021); a text task line has no identity in the store, so a field on the item cannot cover text notes.

## Decision
- An open task whose text starts with the word @ai (after the box) is an AI todo: '- [ ] @ai rebuild the image'. The derived index keeps the kind of each open task: human or ai. The sidebar shows Todo (human tasks only) and AI Todo.
- The MCP tools that add a task (add_item, add_items, change_text, create_note) put @ai on a new task, unless the user asked the agent for a task for the user: then the agent passes for=human. The guide says so.
- A reminder is @YYYY-MM-DD or @YYYY-MM-DD HH:MM in the text of a task, in local time; with no time, 09:00. A done task has no active reminder.
- The Mac app fires a local notification at the time, from the synced text, also offline. The web client fires a browser notification while a tab is open. The server does not read task text (ADR-009) and sends nothing.
- The core derives the reminders (item, time) in the same pass as tags and open tasks; the meta value 'derived' goes up.

## Consequences
Both marks are text: they sync, they show in every client and in an export, and the user can type them. The editor shows @ai and @DATE as chips; a date picker sets @DATE. A reminder with no client open fires when the next client starts (missed reminders show once). Reminders by email or push need a later decision, because the server cannot read the text.
