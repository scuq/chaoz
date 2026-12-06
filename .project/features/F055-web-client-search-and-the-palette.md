---
id: F055
title: Web client: search and the palette
status: planned
phase: P04
tags: [web, search]
decisions: [ADR-034]
files: [web/app/]
---

## Goal
The user finds each note and each command with the keyboard in the web client, as in the app (principle 3).

## Requirements
- The search field over the list finds notes with the search of the core in the worker, with a snippet of the match, after each key inside the budget of principle 1.
- The palette on Ctrl+K, and Cmd+K on a Mac, finds each note and each command and shows the key of each command.
- A note opens at the match.
- The list shows more than 500 notes: it draws only the rows near the screen.

## Acceptance
