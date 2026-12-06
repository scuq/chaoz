---
id: F056
title: Web client: the commands of the editor, and tables
status: planned
phase: P04
tags: [web, editor]
decisions: [ADR-034]
files: [web/app/]
---

## Goal
The editor of the web client has the commands of the editor of the app, so that the keyboard does each action (principle 5), and a table looks like a table.

## Requirements
- The commands of MarkdownCommands.swift: bold, italic, code, heading levels, bullet list, task, toggle done, and table, each with a key that a browser does not keep for itself.
- Return continues a list, a task list, and a quote, and ends it on an empty item, as in the app.
- A table draws as a table outside the line of the cursor (F025), and a tag as a pill, as now.
- A note that the user made and left empty does not stay in the list.
- Tests of the commands with the cases of StylerTests.swift, so that the app and the web client make the same text.

## Acceptance
