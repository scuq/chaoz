---
id: F051
title: Attachments in the web client: the core keeps them behind an interface
status: planned
phase: P04
tags: [web, core, store]
decisions: [ADR-034]
files: [core/src/attach.rs, core/src/store.rs, web/app/]
---

## Goal
A note in the web client shows its images and files, also offline, and a pasted image syncs. The core writes attachments with std::fs (core/src/attach.rs), which a browser does not have.

## Requirements
- The core does the file work of attachments (exists, write, read, delete) through one small interface. The native build keeps the files next to the store as before: the hash, the table, and the att: addresses do not change, and the tests of F032 pass with no change.
- In the browser, the interface keeps each attachment as a file on OPFS, outside the file pool of SQLite, so that each tab can read it.
- The editor shows an image from its att: address, with no network.
- Paste and drop of an image make an attachment, and it syncs in parts as in the app.
- The time of put_attachment in the browser, from Date.now, replaces SystemTime there.

## Acceptance
