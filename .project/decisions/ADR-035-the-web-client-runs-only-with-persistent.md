---
id: ADR-035
title: The web client runs only with persistent storage
status: superseded
date: 2026-12-06
tags: [web, app, store]
superseded_by: ADR-036
files: [web/]
---

## Context
ADR-034 says that the web client asks the browser for storage that stays. A browser can delete the storage of a site by itself. The client then downloads all notes and attachments again: the test store of F046 uses 2.1 GB.
The request navigator.storage.persist() covers the store, the attachments, and the files of the client together. The user cannot always grant it. Safari 27.2 on macOS answered false for a page in a tab, with no question to the user (F046), and gives persistent storage to an installed web app. Chrome decides by itself with no question, and Firefox asks the user: both from the documentation, not tested.
Two ways were compared. A: run with storage that can go away, and warn the user. B: refuse to run.
On 2026-12-06 the owner decided for B, to save bandwidth.

## Decision
- At each start the web client asks for persistent storage, before it opens or downloads a store.
- If the browser refuses, the client does not run. It shows one page that says why, tells the user how to install the client as a web app in this browser, and has a button to try again.
- The pages for sign-in and account security of ADR-028 do not need persistent storage.
- This decision replaces the words 'the client asks the browser for storage that stays' of ADR-034. Each other line of ADR-034 holds.

## Consequences
In Safari, and usually in Chrome, the first visit in a tab ends at the page that asks the user to install the client. The web client is in practice an installed app, and a quick look in a tab of a foreign computer is not possible.
The client never downloads a store into storage that the browser can delete, so a download of all notes happens once for each installation.
The page that refuses needs a text for each browser, and a test in each browser that F049 names. The answers of Chrome, Firefox, and Safari on iOS are not measured yet.
A browser that gives no persistent storage in any way cannot use the web client.
