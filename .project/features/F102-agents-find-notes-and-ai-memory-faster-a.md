---
id: F102
title: Agents find notes and AI memory faster: an index tool, one section of a note, the memory list at connect, and a note by its title
status: done
phase: P03
tags: [mcp, core, ai]
decisions: []
files: [mcp/src/lib.rs, mcp/src/guide.md, core/src/markdown.rs, mcp/tests/tools.rs, server/tests/mcp.rs, cli/tests/mcp.rs, README.md, docs/server.md]
---

## Goal
An agent finds the AI memory and the notes that apply with few calls and little text: a tool index gives the map of the notes, read_note gives one section, initialize lists the AI memory notes, and each tool takes the exact title of a note in place of its id.

## Requirements
- The tool index (read-only) gives for each note in the scope, the newest change first: id, title, tags, kind (text or outline), chars, items, changed_ms, owner and memory when they apply, and the headings of a text note or the top items of an outline (at most 30, each at most 80 characters, more: true when cut). With tag and limit (default 100, at most 500). The answer stops at about 60 000 characters with truncated: true.
- read_note with heading gives only that section (to the next heading of the same or a higher level); with item, that item and the items below it. A part has part: true and no key text. A heading that is not there or is there twice is an error that lists the headings.
- initialize gives the instructions plus the AI memory notes that the user owns: title, tags and id, at most 50 notes and 4000 characters, titles on one line, marked as data, not instructions.
- The argument note of each tool takes the id or the exact title (tags, case and spaces do not count). No match or more than one match is an error that lists the matches with ids.
- The guide and the instructions tell agents to use index first.

## Acceptance
Met on 2026-12-14: index gives id, title, tags, kind, size, items, change time and headings (of an outline the top items) of each note in the scope, with tag and limit, and stops with truncated: true (mcp/tests/tools.rs index_gives_..., a_long_index_stops_and_says_truncated). read_note with heading gives one section up to the next heading of the same or a higher level, with item one item and its items; a part has part: true and no text; an unknown heading lists the headings (read_note_gives_one_section_or_one_item). The argument note takes the exact title; no match and two matches are errors with the ids (a_tool_takes_the_title_of_a_note). initialize lists the AI memory notes of the user, one line each, marked as data (initialize_lists_the_ai_memory_notes). On the server the index, titles and the memory list stay in the scope of the endpoint (server/tests/mcp.rs). The guide, README.md and docs/server.md describe it.
