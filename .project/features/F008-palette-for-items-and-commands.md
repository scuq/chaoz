---
id: F008
title: Palette for items and commands
status: planned
phase: P01
tags: [app, search]
decisions: [ADR-001]
files: [app/]
---

## Goal
One palette (Cmd+K) finds each item and each command, and shows the key of each command (principles 3 and 5).

## Requirements
- Search as the user types, through the core search.
- Open the selected item at the match (ADR-006).
- Each command of the app is in the palette with its key.

## Acceptance
- The user reaches each item and each command with the keyboard only.
- A test finds each command in the palette.
