---
id: F032
title: Ask AI: a help request on a note
status: planned
phase: P03
tags: [ai, app, core]
decisions: [ADR-011, ADR-021]
files: []
---

## Goal
The user asks the AI for help on a note of either kind; an agent finds the open requests through the tools and answers them (ADR-011).

## Requirements
- Note › Ask AI… (Option-Command-A) stores a short request on the note: a field with a stamp, synced like pin and archive (ADR-021).
- The note list marks a note with an open request; the note shows the request and its answer above the text or the outline, with Cancel.
- Tools: open_requests lists the open requests with their notes; finish_request writes the answer and the change sets it made.
- The answer links to Undo AI Change of F031.

## Acceptance
