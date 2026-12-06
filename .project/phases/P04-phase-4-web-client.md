---
id: P04
title: Phase 4: web client
status: planned
---

## Goal
A web client for notes that the server serves under /app (ADR-034). It keeps all notes on the device, works offline, and has the look and the functions of the app. A user installs it as a web app on each platform that has no native app.

## Exit criteria
A user installs the web client from the server on Windows, Linux, Android, and iOS, signs in, and gets their notes.
With the network off, the user captures, edits, and searches notes, and a change syncs when the network is back.
Two tabs and the installed app show the same store with no error, and a change in one shows in the others.
A note with an image shows the image, also offline, and a pasted image syncs to the Mac.
The client does not run with storage that the browser can delete, and tells the user how to install it (ADR-035).
The benchmarks of principle 1 run in Chrome, Firefox, and Safari with each build and pass, also in Safari on iOS.
