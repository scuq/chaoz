---
id: F008
title: Palette for items and commands
status: done
phase: P01
tags: [app, search]
decisions: [ADR-001]
files: [app/Chaoz/, README.md, .project/config]
---

## Goal
One palette (Cmd+K) finds each item and each command, and shows the key of each command (principles 3 and 5).

## Requirements
- Search as the user types, through the core search.
- Open the selected item at the match (ADR-006).
- Each command of the app is in the palette with its key.

## Acceptance
- Command-K opens the palette over the window. Typing searches the notes through the core search and the commands of the menus; > shows only commands. Up, Down, Return, and Escape work it with no mouse.
- Return on a note opens it at the first match with the match selected (ADR-006); Return on a command runs it as the menu does, with its key shown in the row.
- PaletteTests: each of the menu commands is in the palette with its key (such as ⌘N, ⇧⌘T, ⌘⌫, ⌘↩, ⌃⌘S); commands come before notes; with a real store, the keyboard opens a note at position 8 and length 4 and runs a command; Escape closes the palette.
- The palette reads its commands from the main menu, so a new menu item is in the palette with no other change. The sidebar search moved to ⇧⌘F.
