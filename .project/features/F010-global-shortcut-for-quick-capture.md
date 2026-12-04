---
id: F010
title: Global shortcut for quick capture
status: planned
phase: P01
tags: [app]
decisions: [ADR-016]
files: [app/]
---

## Goal
From one global key to the first typed character, the user makes zero decisions (principle 2).

## Requirements
- Two global keys open capture with the focus in the editor, also when the app is in the background: Control-Option-Space, and F4.
- On a keyboard where F1 to F12 are media keys, F4 is fn-F4.
- The user can change or remove each key in the settings.
- The keys use an API that works in the App Sandbox and needs no Accessibility permission (ADR-016).
- The new note needs no title, folder, or tag.

## Acceptance
- From the global key, the user types at once, and the note is saved and found with the palette after a restart.
