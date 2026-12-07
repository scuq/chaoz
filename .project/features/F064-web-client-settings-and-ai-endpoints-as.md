---
id: F064
title: Web client: settings and AI endpoints as in the Mac app
status: done
phase: P03
tags: [web, settings, mcp]
decisions: [ADR-030, ADR-040]
files: [web/app/src/SettingsDialog.svelte, web/app/src/lib/settings.js, web/app/src/lib/endpoints.js, web/app/src/lib/sync.js, web/app/src/worker.js, web/app/src/App.svelte, web/app/src/Account.svelte, web/app/src/NoteView.svelte, web/app/src/OutlineView.svelte, web/app/src/app.css, web/app/src/editor.css, web/app/test/settings.test.mjs, web/app/test/sync.mjs, web/app/test.sh, web/app/README.md, server/src/web.rs, server/tests/admin.rs, server/welcome/connect.md, docs/server.md, README.md]
---

## Goal
The web client has the settings of the Mac app: the theme and the text, the account, and the AI endpoints. The user sees from where the own devices and agents connect.

## Requirements

## Acceptance
Settings in the web client (Alt+, or the button below the sidebar) changes the theme, font size, line height, line width, and the Markdown option at once, and they stay after a reload. It shows the account with a link to /account, and the AI endpoints: make one with a name, scope, and rights, copy the address, make or stop a long token, show the log of the calls, turn it off, and delete it. An agent with the token calls the endpoint, and /account shows it with its client name and address in the connection log of the user. Tests: web/app/test/settings.test.mjs, web/app/test/sync.mjs in Chrome, Firefox, and WebKit, server/tests/admin.rs.
