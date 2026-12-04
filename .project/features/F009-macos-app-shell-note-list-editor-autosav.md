---
id: F009
title: macOS app shell: note list, editor, autosave, themes
status: planned
phase: P01
tags: [app]
decisions: [ADR-006, ADR-007, ADR-013]
files: [app/]
---

## Goal
The macOS app with a note list and the editor, which saves each change with no command (principle 2).

## Requirements
- A layout of up to three panes, each can hide (principle 6).
- Autosave in the background after each change.
- The app calls Store::maintain when the user is idle, for example after 2 seconds with no typing (ADR-013).
- A light and a dark theme in grayscale with one accent, and controls for font size, line height, and line width.
- macOS 27 or later, in the App Sandbox, with the store in the App Group container (ADR-007).
- Bundle identifier at.73c.chaoz, App Group group.6X9SR4MVJ7.at.73c.chaoz, Developer ID team 6X9SR4MVJ7.
- Fonts: IBM Plex Sans for text and IBM Plex Mono for code, in the app bundle with the SIL Open Font License.
- Fallback: if a Plex font cannot load, the app uses SF Pro and SF Mono. For characters that Plex does not have, the font cascade uses SF Pro first, then the system fallback.
- GitHub Actions builds, signs with the Developer ID of the owner, and notarizes the app (ADR-007).
- Benchmark: cold start of the app until the user can type, with the store of 1,000,000 items of F005 (budget 300 ms). A broken budget fails the build.
- The chaoz binary of F004 is in the app bundle, signed with the same team and App Group, and the user can link it into the PATH.
- The app shows a change from the command-line tool: it compares ChaozStore.data_version when it becomes active and when the store file changes, and reads again if the number changed.

## Acceptance
- With the network off, create, edit, and find a note; restart the app and the note is there.
- Each screen passes the review in both themes and in grayscale (principle 6).
