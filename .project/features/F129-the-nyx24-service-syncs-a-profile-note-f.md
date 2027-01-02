---
id: F129
title: The nyx24 service syncs a profile note for each character
status: done
phase: P06
tags: []
decisions: [ADR-050]
files: [core/src/gamedata.rs, mcp/src/lib.rs, mcp/src/guide.md, server/src/mcp.rs, server/tests/mcp.rs, mcp/tests, cli/tests/mcp.rs, docs/server.md, README.md, CHANGELOG.md]
---

## Goal
The nyx24 app now parses the captures itself with the user's own CLI and uploads no screenshots. It syncs its profile of each character to chaoz: one profile note for each character, written by the service token with one tool call. Other games can follow: the character block names its game.

## Requirements
- A new MCP tool put_profile: note (optional), text (the note text with #nyx24/profile), sections (section name -> list of {title, data}). Without note it makes a new profile note; with note it changes a profile note: the text, and each given section is replaced; missing sections stay (a Build goal edited in Game Builds stays).
- Each item block is checked with check_block. Replaced items are purged, not moved to the trash.
- The schema v1 gets optional fields: character game and id, affix stat, item masterwork.
- put_profile is a tool of the nyx24 service token; the service still cannot change other notes or use change_text.
- Tests for the tool and for the service; the guide and docs name the tool.

## Acceptance
The nyx24 service token now calls put_profile: without note it makes a profile note, with note it replaces the text and the given sections and keeps the others (a Build goal stays). Items are checked with check_block, replaced items are purged, a wrong section, slot or a note without the profile tag is refused, and the service cannot write the inbox or other notes with it. The character block takes game and id, the item masterwork and the affix stat. mcp/tests/tools.rs, cli/tests/mcp.rs and server/tests/mcp.rs check this; the guide, docs/server.md, README and CHANGELOG name the tool.
