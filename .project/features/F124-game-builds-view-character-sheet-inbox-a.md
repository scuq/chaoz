---
id: F124
title: Game Builds view: character sheet, inbox and manual entry
status: planned
phase: P06
tags: [web, app, design]
decisions: [ADR-050]
files: [web/app/src/GameBuildView.svelte, web/app/src/GameItemCard.svelte, web/app/src/GameItemForm.svelte, web/app/src/lib/gamedata.js, web/app/src/OutlineView.svelte, web/app/src/NoteView.svelte, web/app/src/App.svelte, web/app/core/src/lib.rs, ffi/src/lib.rs, web/app/test/gamedata.test.mjs, web/app/test/e2e.mjs, README.md]
---

## Goal
The user sees the character at a glance, clears the inbox, and enters what the recordings miss, so that the agent answers build questions with the right data.

## Requirements
- A preset view of a profile note, as Watch Tracker is for F097 Cards: a header with the class, level, world tier and build goal; a grid of the equipped slots (helm, chest, gloves, pants, boots, amulet, two rings, weapons); each card shows name, rarity colour, item power, affixes with a mark on greater affixes, aspect and tempers.
- Select a slot: the card expands with the affix ranges and a compare with the item under History and with each item of the same slot in Inventory.
- A Skills part: the skill bar in its order with ranks, the passives, the key passive; a Paragon part with the boards and glyphs as a list.
- An Inbox part: thumbnails of the captures with their state (pending, parsed, expired soon); buttons Keep, Delete and Delete all parsed; a count and the storage that they use.
- Manual entry: a form for an item (slot from a list, rarity, item power, affixes from a list per slot with free text, greater affix switch, aspect, tempers) and for the Build goal (name, a link to a guide, wanted affixes in order, the stats to reach). The form writes the same nyx24 block as an agent, so the check of the schema applies.
- Keys: 1–9 select a slot, e edits, c compares, d d deletes a capture in the inbox. The view stays readable at a narrow width and in the dark theme; the outline of the note stays available.

## Acceptance
Open a profile: the equipped slots, skills and the inbox show. Enter a ring by hand; the agent reads it from read_note. Compare shows the old values. Delete all parsed empties the inbox and the storage count falls. The Chrome, WebKit and macOS tests passed.
