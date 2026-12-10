---
id: F084
title: The server puts the scope tag and the mark tag of an agent on the tag line
status: done
phase: P03
tags: [server, mcp]
decisions: [ADR-030]
files: [core/src/markdown.rs, server/src/mcp.rs, server/tests/mcp.rs, README.md, docs/server.md]
---

## Goal
A note that an agent creates or changes shows the scope tag and the mark tag as badges under its title, in a text note and in an outline, as + Tag adds them (F075). Before, the server put the tag on a new last line, which an outline hides.

## Requirements
- core: markdown::add_to_tag_line(text, tag) gives the text with the tag on the tag line, or a new tag line under the title, as tagline.js addTag. None if the title line or the tag line has the tag (case ignored).
- The server uses it for the scope tag on create and for the mark tag on create and on each change.

## Acceptance
core markdown::add_to_tag_line puts a tag on the tag line or a new tag line under the title, and skips a tag that the title line or the tag line has (a_tag_goes_on_the_tag_line_under_the_title). The server adds the scope tag and the mark tag there: create_note gives 'Notes of the call\n#work #ai-assisted', and change_text gives 'Plan #work\n#ai-assisted\n\nship it today' in the version of the change (server/tests/mcp.rs).
