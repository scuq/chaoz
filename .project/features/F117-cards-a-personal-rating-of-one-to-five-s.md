---
id: F117
title: Cards: a personal rating of one to five stars on a card, as the line Rating: N/5 of the item
status: done
phase: P02
tags: [web, outline]
decisions: []
files: [web/app/src/lib/cards.js, web/app/src/OutlineCards.svelte, web/app/src/OutlineView.svelte, web/app/test/cards.test.mjs, web/app/test/e2e.mjs, mcp/src/guide.md, README.md]
---

## Goal
The user gives a card a personal rating of one to five stars, such as a watched movie or series in Watch Tracker. The rating is plain text in the item, so that other card collections (books, games) use it too.

## Requirements
- The rating is the line Rating: N/5 (N from 1 to 5) in the text of an item, after the title line. It syncs with the note and shows as text in Outline.
- Each card in Cards, and each watched or rated movie and series in Watch Tracker, shows five stars. A click on a star sets the rating; a click on the current rating removes the line.
- The stars work in the read mode, as a watch mark does, and not on a shared note that the user cannot change. A rating change is one undo step.
- The details of a card do not show the rating line.
- The MCP guide tells agents the form of the line, and to write a rating only when the user gives it.

## Acceptance
Met on 2026-12-27: cards.test.mjs sets, replaces and removes the line Rating: N/5 with the other text kept, ignores a title line, and hides the line from the details. e2e.mjs in Chrome, Firefox and WebKit marks a movie watched in Watch Tracker, rates it 4 of 5, and finds the line Rating: 4/5 in the item. The MCP guide and the README describe the line.
