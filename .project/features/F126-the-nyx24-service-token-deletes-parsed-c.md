---
id: F126
title: The nyx24 service token deletes parsed captures
status: done
phase: P06
tags: []
decisions: [ADR-050]
files: [mcp/src/lib.rs, server/src/mcp.rs, server/tests/mcp.rs, docs/server.md, mcp/src/guide.md, README.md, web/app/src/SettingsDialog.svelte, CHANGELOG.md]
---

## Goal
The watch loop and publish of nyx24 delete the captures that an agent parsed, within about 10 seconds, without a person. The service token gets delete_captures, but only with parsed: true: it cannot delete a capture by id, so it removes only what an agent marked done, and it still cannot read a profile note.

## Requirements

## Acceptance
The service token of the nyx24 preset lists and may call delete_captures. With parsed: true it deletes the captures that an agent marked done; with ids, or ids and parsed, it is refused, and on a profile note it is refused. It still cannot read a profile note. Server test the_nyx24_preset_gives_the_service_the_inbox_and_the_agents_the_scope passes. docs/server.md, the guide and README say it.
