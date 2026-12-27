---
id: F113
title: iOS: sign-in with ASWebAuthenticationSession and sync in the foreground and in BGAppRefreshTask
status: planned
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [sync/src/login.rs, sync/src/lib.rs, sync/tests/client.rs, ffi/src/, server/src/oauth.rs, server/tests/accounts.rs, app/ChaozShared/Sources/ChaozShared/SyncController.swift, app/ChaozMobile/, scripts/ios-project.py, docs/server.md, README.md]
---

## Goal
The iOS app signs in to the server and syncs with no user action while it runs.

## Requirements
- sync/src/login.rs has a step that begins the sign-in for a given redirect and gives the URL, and a step that finishes it from the callback URL. The FFI exposes both. The loopback sign-in of the Mac app and the command-line tool stays.
- The iOS app runs the sign-in in ASWebAuthenticationSession with chaoz://callback.
- The server accepts the redirect chaoz://callback for the client registration (ADR-028). A server test covers it.
- Sync runs at launch, on the return to the foreground, on the live channel while the app is active (as F088), and in BGAppRefreshTask.
- A change on the phone shows on the Mac at once when both are open.

## Acceptance
