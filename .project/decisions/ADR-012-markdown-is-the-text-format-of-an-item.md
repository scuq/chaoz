---
id: ADR-012
title: Markdown is the text format of an item
status: accepted
date: 2026-12-04
tags: [store, editor]
superseded_by:
files: [docs/principles.md]
---

## Context
The owner fixed this decision before docs/principles.md. That document says that each fixed decision gets a decision record when the first features are filed. The user knows Markdown, each AI model writes it, and pasted text from other tools is usually Markdown. Djot is faster to parse, but few people and tools know it.

## Decision
The text of an item is CommonMark with task lists, tables, and strikethrough. chaoz adds a small number of marks in the text, such as #tag and [[link]], and no more syntax of its own. The tree, the state, the dates, and the tags of an item are fields in the store, not syntax in the text.

## Consequences
One incorrect character cannot break an outline. The core needs a Markdown parser with these extensions for export and for named subitems (ADR-002). The Swift styler of the editor must agree with it (ADR-006).
