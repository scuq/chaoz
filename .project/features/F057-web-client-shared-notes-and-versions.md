---
id: F057
title: Web client: shared notes and versions
status: planned
phase: P04
tags: [web, sync]
decisions: [ADR-034, ADR-029]
files: [web/app/]
---

## Goal
The web client has the functions of the app for notes that users share and for the versions of a note (F033, F034), so that a shared note behaves the same on each client.

## Requirements
- A note that a different user shares read-only cannot be edited in the editor, and the list and the header of the note say who shares it and with which role.
- The user shares a note with a user as read-only or read-write, changes the role, ends the share, and leaves a note of a different user.
- The user sees the versions of a note, reads one, and restores one.
- A change that the server refused shows to the user as taken back, not as a silent loss.
- An attachment of more than 16 MB comes when the user opens its note.

## Acceptance
