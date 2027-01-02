---
id: F130
title: The nyx24 service syncs the rules of game seasons, and agents save them
status: done
phase: P06
tags: []
decisions: [ADR-050]
files: [core/src/gamedata.rs, mcp/src/lib.rs, mcp/src/guide.md, server/src/mcp.rs, server/tests/mcp.rs, mcp/tests, cli/tests/mcp.rs, docs/server.md, README.md, CHANGELOG.md]
---

## Goal
The nyx24 app keeps the rules of each game season (its Nyktikon: damage formulas and constants per game and season). They sync to chaoz in a rules note, and agents in Claude or ChatGPT read them and save a researched season over MCP.

## Requirements
- A rules note has the tag #nyx24/rules; each top item is one season with one block of the new type rules (game, season, constants with 10 numbers, main_stat, buckets, stat_bucket, steps, notes, sources, and texts name, patch, start, status, researched, by, time). check_block checks the shape only.
- change_text, add_item, add_items and create_note check the blocks of a rules note, with no settle_slots.
- A new tool put_rules: note (optional), text (with #nyx24/rules), seasons (list of rules blocks, unique season, at most 100). Without note it makes a rules note; with note it replaces the text, replaces the item of each given season in place, and adds a new season at the end. Other seasons stay.
- The nyx24 service token has put_rules and may index and read rules notes, still no other notes.
- Tests for the schema, the tool and the service; the guide, docs/server.md, README and CHANGELOG name rules notes and put_rules.

## Acceptance
The nyx24 service token now calls put_rules: without note it makes a rules note (#nyx24/rules) with one top item per season, with note it replaces the text and the item of each given season in place, adds a new season at the end and keeps the others. check_block knows the type rules (game, season, the 10 numeric constants, main_stat, buckets, stat_bucket, steps, notes, sources) and names the field of an error, such as field constants.armor_cap: necessary. change_text, add_item, add_items and create_note check the blocks of a rules note, with no settle_slots. A bad block, a season twice, a block of another type and a note without the rules tag are refused. The service token has 6 tools, indexes and reads rules notes, and still sees no other notes. core gamedata tests, mcp/tests/tools.rs, server/tests/mcp.rs and cli/tests/mcp.rs (24 tools) check this; the guide (Rules notes, with the research steps and the ranges of nyx24), docs/server.md, README and CHANGELOG name rules notes and put_rules.
