---
id: ADR-050
title: The tag nyx24 marks game data notes of the nyx24 service, with their own view and hard delete
status: accepted
date: 2027-01-01
tags: [core, mcp, nyx24]
superseded_by:
files: []
---

## Context
nyx24 (../nyx24) watches the NVIDIA replays of Diablo IV, crops the item tooltips and the skill screens, and needs a place that Claude and ChatGPT reach over MCP. chaoz has MCP endpoints on the internet, image attachments, and get_image. Captures are many images that live only until an agent parses them; the trash and the versions would keep them. ADR-044 says that a second tag with a meaning in core follows the pattern of ai-memory.

## Decision
A note with the tag #nyx24 (or a tag below it, such as #nyx24/d4) is a game data note. Core leaves it out of All, Todo, Today, the tag list and search, as with ai-memory, and the view Game Builds lists it. Two kinds: an inbox note (#nyx24/inbox) that holds captures as items, and a profile note (#nyx24/profile) that holds one character. An item in an inbox note has no trash: delete removes it, its versions lose the image line, and core deletes the bytes when no other text refers to them. Each capture has an expiry line like the files of F101. The check uses the tag index.

## Consequences
nyx24 needs no MCP server of its own. The storage of a capture ends when it is parsed or expires, not when the trash is emptied. Undo AI Change and restore of a version cannot bring back a deleted capture image. Each new caller of Store::notes chooses whether it wants game data notes, as with memory notes.
