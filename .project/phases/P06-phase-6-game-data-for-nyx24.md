---
id: P06
title: Phase 6: game data for nyx24
status: planned
---

## Goal
chaoz stores the captures and the character profiles of nyx24, gives them to agents over MCP, deletes parsed captures for good, and shows a build view that the user can edit.

## Exit criteria
nyx24 uploads a session of about 50 captures in a few calls. An agent in Claude and in ChatGPT parses them into a profile note and deletes them; the server has no bytes of them after the delete. Unparsed captures go after their expiry. The user opens Game Builds, sees the equipped items, skills and the inbox, enters an item and a build goal by hand, and the agent reads them. The list and search benchmarks stay in their budgets.
