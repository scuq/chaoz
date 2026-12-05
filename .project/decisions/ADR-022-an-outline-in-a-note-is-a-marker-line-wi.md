---
id: ADR-022
title: An outline in a note is a marker line with the id of a top-level child
status: superseded
date: 2026-12-05
tags: [app, outliner, item]
superseded_by: ADR-023
files: [app/Chaoz/Sources/ChaozApp/Outliner/NoteParts.swift]
---

## Context
F021 lets a note have text before, between and after its outlines, and more than one outline. A note is one text plus child items (ADR-002), and before F021 the children always showed after the text. The note text must keep where each outline stands, so that the place survives edits, sync (ADR-004 merges the text), export, and the command-line tool. ADR-002 asks for Markdown and no new syntax if possible. The owner asked for prose below an outline on 2026-12-05.

## Decision
- A named outline is a top-level child of the note. Its text is the name, and its children are the outline.
- The note text marks the place of an outline with a line of its own: <!-- outline:ID -->, where ID is the item id of the child. An HTML comment is legal Markdown and does not show in other Markdown apps.
- The id, not the name, is in the marker: a new name keeps the place.
- The note view shows the text in parts between the markers, each part an editor, and the outline of each marker at its place. A child with no marker shows after the text, as before F021. A note with no marker shows as before.
- A marker of an id that is no top-level child, or the second marker of an id, shows nothing and stays in the text.
- When the app deletes, merges or indents a top-level child, it removes the marker line of that child.
- Insert Outline makes a child named Outline after the children with a marker above the place, and writes the marker after the line of the cursor.

## Consequences
Edits of the text around an outline cannot remove its marker, because a part of the text never holds a marker line. Notes without outlines stay plain text. The search index and the command-line tool see the marker line until export and search learn to skip it: F017 (export) must write the outline at its marker. The order of the outlines in the note view comes from the text; the outline view shows the children in the order of the store, and a move of an outline in the outline view does not move its marker.
