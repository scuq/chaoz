---
id: F104
title: A hex colour code such as #E05252 is not a tag
status: done
phase: P03
tags: [core, web, mcp]
decisions: [ADR-021, ADR-046]
files: [core/src/markdown.rs, core/src/notes.rs, core/src/store.rs, web/app/src/lib/styler.js, web/app/src/lib/tagline.js, mcp/src/guide.md]
---

## Goal
Colour codes that agents write into notes no longer fill the sidebar with tags such as 141414.

## Requirements
- core markdown::tags and is_tag_line skip a word of 3, 4, 6 or 8 hex digits after '#'.
- The styler and tagline.js of the editor use the same rule.
- meta 'derived' = 2: an older store derives its tags again at open.
- The MCP guide says that a colour code is not a tag and asks to put such values in backticks.

## Acceptance
A colour code (#E05252, #141414, #141414cc, #fff) is not a tag in the core scan, the tag line, and the editor styler; #2027, #123 and #13857 stay tags (markdown.rs a_colour_code_is_not_a_tag, styler and tagline tests). A store with meta 'derived' 1 derives its tags again at open and drops the colour tags (core/tests/notes.rs). The MCP guide says that a colour code is not a tag and asks for backticks around such values.
