---
id: F083
title: Change an AI endpoint, and a mark tag on each note its agent creates or changes
status: done
phase: P03
tags: [server, mcp, app, web]
decisions: [ADR-030]
files: [server/src/mcp.rs, server/src/store.rs, server/tests/mcp.rs, ffi/src/lib.rs, app/Chaoz/Sources/ChaozApp/Endpoints.swift, app/ChaozShared/Tests/ChaozSharedTests/EndpointTests.swift, web/app/src/SettingsDialog.svelte, web/app/src/lib/endpoints.js, web/app/test/settings.test.mjs, web/app/test/sync.mjs, README.md, docs/server.md]
---

## Goal
The user changes the name, scope, rights, end date and mark tag of an AI endpoint in the Mac app and the web client. The address, the token and the OAuth connections stay. An endpoint can have a mark tag: the server puts it on each note that the agent of the endpoint creates or changes, in the same version as the change. The mark tag can be the scope tag or another tag.

## Requirements
- The server keeps mark_tag in the endpoints table and adds the column to an old database.
- PATCH /v1/endpoints/{id} and POST take mark. An empty mark clears it. A mark with a space is refused.
- create_note adds the scope tag and the mark tag. Each change tool adds the mark tag to the note when the note does not have it.
- The consent page names the mark tag.
- Mac app: selecting an endpoint fills the form; Save Changes changes it; New clears the form. A Mark tag field.
- Web client: Edit on each endpoint loads it into the form; Save Changes; Cancel. A Mark tag field.
- The rights text shows the mark tag.

## Acceptance
PATCH /v1/endpoints/{id} changes name, scope, rights, end date and mark; the address, the long token and OAuth connections stay; an empty mark clears it and a mark with a space gets 400. With a mark, create_note adds the scope tag and the mark tag in one version, and each change tool adds the mark to the note in the version of the change, also when the agent's text left it out (server/tests/mcp.rs a_changed_endpoint_keeps_its_address_and_marks_each_note_of_its_agent). An old database gets the column mark_tag (an_old_database_gets_the_column_of_the_mark_tag). Mac app: selecting an endpoint fills the form, Save Changes changes it, New empties it, Mark tag field (EndpointTests). Web client: Edit loads the endpoint, Save Changes keeps id, address and token, the list shows '#ai · read, write, marks #ai-assisted' in Chromium and WebKit (web/app/test/sync.mjs, settings.test.mjs).
