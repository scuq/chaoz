---
id: F048
title: Web client base: the server serves /app, and the core runs in a worker
status: planned
phase: P04
tags: [web, server, core]
decisions: [ADR-034, ADR-027]
files: [web/app/, server/src/web.rs, server/src/app.rs]
---

## Goal
The first part of the web client that the other features build on: the server serves the files of the client under /app from its binary, and the page starts the core as WebAssembly in a dedicated worker with the store on OPFS (F046).

## Requirements
- A directory web/app/ holds the client. One command builds it, and the build of the server puts the files into the binary.
- The server serves /app with a content security policy that allows WebAssembly and a worker and nothing from other origins. The files have names with a hash and a long cache time.
- A service worker keeps the files of the client, so that the client starts with no network. A manifest lets the user install it.
- The page shows the list of notes of an empty or existing store and the text of one note. The interface thread never touches the store.
- The benchmarks of F046 run against this client in Chrome, Firefox, and Safari in the build. The first run in Safari on iOS is part of this feature (ADR-034).

## Acceptance
