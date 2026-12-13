---
id: F094
title: Public links: share one note by a secret link, read or read-write, for people without an account, ending after 2 weeks by default
status: planned
phase: P03
tags: [server, web, app, security]
decisions: []
files: []
---

## Goal
The owner shares one note with people who have no account: a secret link, Read or Read & Write, with an end date (default 2 weeks, at most 90 days, a server setting). The visitor opens a light page with the editor or the outline of chaoz; edits of both sides merge.

## Requirements
Decisions of the user (2026-12-13):
- Anyone with the link reads; to edit, the visitor types a name once; the history shows 'link: NAME'.
- The visitor page is a light page (not /app, no local store) with the CodeMirror editor and the outline view of chaoz.
- Concurrent edits merge: the visitor sends text with its base version, the server merges with Loro (fork at base, update, import); the page polls for changes every few seconds; the owner's devices get changes over /v1/live (share::tell).
- Text notes and outlines, both modes. Move the outline_edit steps (web/app/core/src/lib.rs, ffi/src/lib.rs) into core so the server runs them.

Design:
- Table links in server.db like endpoints: id, owner, note, role, name, ends_ms, enabled, token_hash UNIQUE, created_ms. Token chaoz_link_ + 32 random bytes (accounts::token), stored as digest only.
- Each request checks: enabled, not ended, owner not locked, note owned by the owner and not in the trash. Only the owner makes links. Images only of the note (attach.rs check).
- Per-link rate limit, check_room, body limit; PAGE_HEADERS CSP, no-store, Referrer-Policy no-referrer.
- Author { id: link:ID, name: link: NAME }; connections::seen with a new Kind Link (no note id); audit link_made, link_ended, no content.
- Owner UI: note menu Public Link… in the web client and the Mac app: role, end date, Copy Link, list with off switch, end date, delete.
- A decision record: a link is a new kind of author and connection.
- Steps: 1 links and read page, 2 editing text and outlines, 3 Mac app. Tests: server (token, end, off, locked, wrong note, rate limit), core merge, web e2e.

## Acceptance
