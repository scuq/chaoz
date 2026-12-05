---
id: F036
title: Ask AI: a help request on a note
status: planned
phase: P03
tags: [ai, app, core]
decisions: [ADR-030]
files: []
---

## Goal
The user marks a note of either kind as a help request for the AI, and an agent finds it, does the work, and answers (ADR-030).

## Requirements
- Note > Ask AI (Option-Command-A) stores a request text on the note. The request is shared data of the note and syncs.
- The note list marks a note with an open request. The note shows the request, its state, and the answer above the text or the outline, with Cancel.
- The tools open_requests, take_request, and finish_request, in the scope of the endpoint. finish_request stores the answer and the versions that the agent made.
- The answer has a command Show Changes, which opens the history at those versions (F034).
- Test of the example of the owner: a note with a pasted screenshot and the request 'make a clean note of this'. A scripted agent reads the image, rewrites the note, and finishes the request. The change shows on the client, and a restore brings the first text back.

## Acceptance
