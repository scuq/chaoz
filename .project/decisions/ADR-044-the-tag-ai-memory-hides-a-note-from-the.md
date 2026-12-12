---
id: ADR-044
title: The tag ai-memory hides a note from the lists, tags and search of the user
status: accepted
date: 2026-12-12
tags: [core, mcp]
superseded_by:
files: []
---

## Context
Agents of different kinds (Claude, ChatGPT, others) work on the same notes through MCP and need a place to leave what the next agent must know. Such notes in the normal lists, the tag list and search clutter the user's view. Until now core gave no tag a meaning (ADR-021); archive is a personal flag that does not travel with a shared note and that agents cannot set.

## Decision
A note with the tag #ai-memory (or a tag below it) is an AI memory note. Core leaves it out of every list filter except Memory, Archived and Trash, out of Store::tags(), and out of search unless SearchOptions.include_memory is set. NoteFilter::Memory lists these notes; the web client and the Mac app show it as the view AI Memory. Store::notes_with(filter, limit, true) and include_memory let a caller see them: the MCP backends do, the user's clients do not. The scope of an MCP connection still applies. The check uses the derived tag index (TAGGED, note_has_tag), never a client regex.

## Consequences
Agents need no new tool: list_notes and search give memory notes with memory: true. The marking travels with the text, so it syncs, is shared and is in the versions. Each new caller of Store::notes must choose whether it wants memory notes; backup, export and sync code use notes_with(.., true). A second tag with a meaning in core must follow the same pattern.
