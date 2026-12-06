---
id: F054
title: Web client: sign-in and sync with the server
status: done
phase: P04
tags: [web, sync, server]
decisions: [ADR-034, ADR-028, ADR-029]
files: [sync/src/proto.rs, sync/src/lib.rs, sync/src/vault.rs, sync/Cargo.toml, web/app/core/src/sync.rs, web/app/core/src/lib.rs, web/app/src/lib/sync.js, web/app/src/lib/account.js, web/app/src/Account.svelte, web/app/src/lib/store.js, web/app/src/worker.js, web/app/test/sync.mjs]
---

## Goal
The web client is a device of its user: it signs in, gets the notes of the user, and syncs each change with no user action, as the app does. Today a new client has an empty store (F048).

## Requirements
- The client signs in through the pages of ADR-028, and the server knows it as a device that the user can revoke.
- The sync of the crate sync runs in the worker with fetch and the live channel of the server. The blocking HTTP client and the keychain of the crate are not in the browser build.
- Note batches, personal data, and attachments sync as in the app. Attachments go in parts, and the files are those of F051.
- With no network the client works on, and it syncs when the network is back. A change shows on a second online device inside the budget of principle 1.
- The first sync starts only after the gate of ADR-035, and the client shows its progress.
- Tests against a server of the test suite with two clients: a browser and the command-line tool.

## Acceptance
Met on 2026-12-06, with the open points at the end.
- The sync crate has the steps of a sync with no network in sync/src/proto.rs: what a device sends, what an answer of the server means, how the changes of the server go into the store, and which attachments go and come. The Client of the app and the command-line tool uses these steps around its blocking requests, with no change of its interface: the tests of the crate and of the app pass. The crate builds for WebAssembly with no Client, no sign-in through the system browser, and no keychain.
- web/app/core/src/sync.rs puts the same steps around the requests of the browser, which do not block. No step keeps the store while it waits for the server, so the worker answers the page during a sync. The store of the worker has the lock of the app around it.
- web/app/src/lib/sync.js in the worker gives the requests the token of the device, gets a new token before the old one ends and after an answer 401, with one refresh at a time, and keeps the sign-in in a file on OPFS. A sync runs at the start, one second after a change, when the live channel says that a different device changed a note, when the network comes back, and with Sync now. It starts only after the store is open, so after the gate (ADR-036).
- The sign-in is the authorization code flow with PKCE (web/app/src/lib/account.js): the client registers itself with the redirect address /app/, the user approves on the consent page of the server, and the client changes the code into tokens. The server needed no change. The account page lists the device as chaoz web with the name of the browser.
- The foot of the sidebar shows the account, the progress by note, and where the notes are: on the server, on the way, or on this device only with no connection or with a full storage. Sign out ends the connection on the server and keeps the notes.
- web/app/test/sync.mjs is in web/app/test.sh. It starts chaoz-server with a new data directory, makes an account with a password and an authenticator app, and passes in Chrome 151, Firefox 159, and the WebKit 27.2 of Playwright, three runs: the client signs in and sends a note that it had. The command-line tool signs in as a second device and gets it. A note of the command-line tool shows in the browser 56 ms to 72 ms after its sync (budget 2 s). An edit with a pasted image reaches the command-line tool with the bytes of the image. With the server stopped the client keeps the changes, says so, and sends them after the restart. A second browser with an empty store gets the notes and the image (Chrome and Firefox). The account page lists both devices, and after a sign-out the notes stay.
- Found and fixed: the sync and the live channel asked for a new token at the same moment, and the second request with the same refresh token ended the connection.
- Open: shares, read-only notes, and versions in the client are in F057, with attachments of more than 16 MB. The sign-in in an installed app is not tested: the manifest now has the scope of the whole server, so that the pages of the sign-in stay in the window of the app. The second browser is not tested in the WebKit of Playwright, where two profiles share the files of a site. Safari itself is not in the automatic tests. A first sync of many thousand notes is not measured.
