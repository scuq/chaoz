---
id: ADR-002
title: The note is the item, and named subitems are a derived index
status: accepted
date: 2026-12-04
tags: [store, search, core, item]
superseded_by:
files: [docs/principles.md]
---

## Context
The item format must be fixed before phase 1 (open question in docs/principles.md).
An item could be the note only, or each block of text in a note, such as each list entry, heading, and task line.
If each block is an item, the notepad must edit thousands of items as one text, and the prose editor of principle 6 gets harder.
The owner decided on 2026-12-04 that the note is the item.
The owner also wants named subitems: parts of a note that have a name, which the user finds with the search, and which can need an index later.
ADR-001 said to test an index with one row for each block before the item format is fixed.

## Decision
The item is the unit that the user creates: a note, or a node of an outline.
The text of a note, also a task line or a heading in it, is part of the item and is not an item.
A named subitem is a part of the text of a note that has a name.
The core derives named subitems from the text on each save and writes them to a separate table: item id, name, and position in the text.
The subitem table is a cache. The core can delete it and build it again from the text, and sync never sends it.
A link or a search hit addresses a subitem by the item id and the name.
Phase 1 has no subitem table. The search finds the note, and the editor shows the match in the text.
The subitem table comes with the later phase for the depth of search.

## Consequences
The store, the sync, and the undo work on whole items only.
The subitem index can come later with no change to the item format and no migration of data, because it comes from the text.
Only named parts get index rows, not each block. Thus the block test of ADR-001 is not necessary, and the index stays near the size of the item count.
A change of the name of a subitem breaks the links to it.
The syntax that names a subitem is open, and must use Markdown or the marks of principle 4 (for example a heading), with no new syntax if possible.
A task line in a note is text. Whether it can have a state in the store or a reminder is open, and it can make it a named subitem.
To move a subitem into an outline, the user cuts the text and the outline makes a new item.
