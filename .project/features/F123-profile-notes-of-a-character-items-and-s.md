---
id: F123
title: Profile notes of a character: items and skills as structured blocks
status: done
phase: P06
tags: [core, mcp, web]
decisions: [ADR-050]
files: [core/src/gamedata.rs, core/src/lib.rs, core/Cargo.toml, docs/dependencies.md, mcp/src/lib.rs, mcp/src/guide.md, mcp/tests/tools.rs, web/app/src/lib/gamedata.js, web/app/test/gamedata.test.mjs, web/app/test.sh]
---

## Goal
A profile note holds one character in a shape that agents, the view and nyx24 read the same way.

## Requirements
- A profile note (#nyx24/profile) is an outline: the sections Character, Build goal, Equipped, Inventory, Skills, Paragon and History; one item per item or skill.
- The text of an item is a short title line and one fenced block ```nyx24 with JSON: slot, name, rarity, item power, implicits, affixes (with greater affix and value range), tempers, aspect, sockets, source capture, and the time.
- core/src/gamedata.rs checks a block against the schema, version 1. change_text and add_items refuse an invalid block with an error that names the field; the view shows an invalid block as text.
- A new item in a slot moves the old item under History with its time, so compare has the old values.
- The guide has a section Game data: the layout, the schema, the rule to keep a parsed item and delete its capture, and to read the Build goal first.

## Acceptance
A #nyx24/profile outline has the sections Character, Build goal, Equipped, Inventory, Skills, Paragon, History. Items hold a ```nyx24 JSON block. The schema v1 check in core/src/gamedata.rs refuses a bad block with an error that names the field (for example affixes[0].value). A new item in an Equipped slot moves the old one under History with the field replaced, and the tool answer names it in moved_to_history. The guide has a Game data section. mcp test an_agent_keeps_the_items_of_a_character_in_a_profile and the gamedata unit tests pass.
