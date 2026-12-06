---
id: F049
title: Web client: a start gate that needs persistent storage
status: planned
phase: P04
tags: [web, store]
decisions: [ADR-035, ADR-034]
files: [web/app/]
---

## Goal
The web client runs only when the browser gives persistent storage, so that it never downloads a store that the browser can delete (ADR-035).

## Requirements
- At each start, before the store opens, the client asks with navigator.storage.persist().
- With the answer no, the client opens no store and downloads nothing. It shows one page: the reason, how to install the client in this browser, and a button to try again.
- The text of the page fits the browser: Safari on macOS and iOS, Chrome on the desktop and on Android, Firefox, and Edge.
- Measure and record the answer of each of these browsers for a page in a tab and for the installed app.
- The pages for sign-in and account security work with no persistent storage.

## Acceptance
