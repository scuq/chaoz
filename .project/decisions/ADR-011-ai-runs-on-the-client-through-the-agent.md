---
id: ADR-011
title: AI runs on the client through the agent tool of the user
status: superseded
date: 2026-12-04
tags: [ai]
superseded_by: ADR-030
files: [docs/principles.md]
---

## Context
The owner fixed this decision before docs/principles.md. That document says that each fixed decision gets a decision record when the first features are filed.

## Decision
The AI runs on the client with the subscription of the user, never on the server. chaoz is neutral to the provider from the first version of the AI function. chaoz gives the agent tools to search, read, and write items. chaoz works fully with no AI.

## Consequences
The server takes no part in the AI. ADR-007 sets how the agent connects in the App Sandbox: the agent tool starts the command-line tool of chaoz as its tool server. Each AI change goes through the same commands as the user and can be undone (principle 9).
