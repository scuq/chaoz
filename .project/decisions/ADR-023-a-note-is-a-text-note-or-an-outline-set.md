---
id: ADR-023
title: A note is a text note or an outline, set by its items
status: accepted
date: 2026-12-05
tags: [app, outliner, item]
superseded_by:
files: []
---

## Context
The note view of F020 showed the text of a note and its items in one scroll, and F021 (ADR-022) put named outlines between the paragraphs. In use on 2026-12-05 the mix did not behave well: the cursor, the keys, undo and the markers in the text acted in surprising ways. The owner asked on 2026-12-05 that a note be an outline completely or a text note completely, with nothing in between.

## Decision
- A note with items (children) is an outline; a note without items is a text note. The content sets the mode; the app keeps no mode for each note.
- An outline shows only the first line of the note text, as the title row. The rest of the text stays in the store and in exports, but the outline does not show it.
- Focus Outline (Shift-Command-O) converts: in a text note, the lines after the title become items (Lines to Items), or an empty first item if there are none; in an outline, the items become Markdown list lines after the text and go to the trash.
- The note view of text and items together (F020) and named outlines between paragraphs (F021, ADR-022) go away. The app removes the marker lines of ADR-022 from the text of a note when it opens the note.

## Consequences
One view at a time: the outliner has no prose rows, no text parts and no markers, and the text editor has no items. A note whose last item goes away is a text note the next time it opens. Text after the title of an outline is hidden until the note converts back to text. The command-line export no longer reads markers; the items follow the text. ADR-022 is superseded.
