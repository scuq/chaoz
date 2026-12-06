---
id: ADR-036
title: The web client runs with persistent storage or as an installed app
status: accepted
date: 2026-12-06
tags: [web, app, store]
superseded_by:
files: [web/]
---

## Context
ADR-035 says: the web client runs only when the browser gives persistent storage, so that it never downloads a store that the browser can delete.
F049 built that gate and measured the browsers on 2026-12-06. Safari 27.2 on macOS answers no to navigator.storage.persist() for a page in a tab and for the client that the user installed with File, Add to Dock, also after a click. So ADR-035 keeps each user of Safari out, and Safari is the only engine on iPhone and iPad. The installed app does say that it is installed: display-mode standalone and navigator.standalone are true.
Chrome 151 answers no to a page in a tab with no question. Firefox 159 asks the user.
Three ways were compared. A: run with the answer yes, or as an installed app. B: keep ADR-035, with no web client in Safari. C: always run, and warn the user.
On 2026-12-06 the owner decided for A.

## Decision
- This decision replaces ADR-035.
- At each start, before it opens or downloads a store, the web client asks for persistent storage. It runs if the browser gives it, or if the client runs as an installed app (display-mode standalone, or navigator.standalone).
- In a tab with no persistent storage the client does not run. It shows one page that says why, tells the user how to install the client in this browser, and has a button to try again. It then opens no store, loads no core, and keeps no files.
- The pages for sign-in and account security of ADR-028 do not need persistent storage.

## Consequences
In Safari and in Chrome, a user installs the client before the first use: a tab shows only the page that says how. A quick look at the notes in a tab of a foreign computer is not possible.
For an installed app in Safari the client trusts the rule of Safari that it keeps the data of an installed web app, and does not delete it after days with no use as it does for a site in a tab. That rule is from the documentation of WebKit and is not measured. If Safari deletes the store of an installed app, the client downloads the notes again, and notes that were not yet synced are lost: the client must show such notes as at risk (ADR-034).
An installed app in a browser that deletes its data is not found by this gate. The client can find it later: an empty store on a device that the server knows.
Open measurements: the installed app in Chrome, Edge, and Chrome on Android, and Safari on iOS.
