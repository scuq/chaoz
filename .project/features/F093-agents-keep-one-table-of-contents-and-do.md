---
id: F093
title: Agents keep one table of contents and do not save a text with the note in it twice
status: done
phase: P03
tags: [mcp]
decisions: []
files: [mcp/src/lib.rs, mcp/src/guide.md, mcp/tests/tools.rs, docs/server.md]
---

## Goal
Several agents change the same note. The note keeps one [[_TOC_]], and a text that holds the note twice (an agent's replace expanded $`) is refused, not saved.

## Requirements

## Acceptance
create_note and change_text keep the first [[_TOC_]] line and remove the others, add one after the title and tag line to a text with a heading and none, and refuse a text with its title and second line more than once; the note does not change (mcp/tests/tools.rs an_agent_keeps_one_table_of_contents). The guide and the tool text tell agents to send literal text.
