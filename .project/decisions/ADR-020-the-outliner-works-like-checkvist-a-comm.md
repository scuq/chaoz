---
id: ADR-020
title: The outliner works like Checkvist: a command mode first, Return adds the next item
status: accepted
date: 2026-12-05
tags: [app, outliner]
superseded_by:
files: []
---

## Context
ADR-008 made the outliner feel like a text editor: a click types at once, Return splits the item, and Escape starts a navigation mode. On 2026-12-05 the owner tried F012 and F018 and found it not intuitive: the note text and its items looked alike, and Return in the first row made empty lines of the note. The owner asked to work like Checkvist, which the owner uses.
The help of Checkvist (checkvist.com/help, read on 2026-12-05) describes two modes: a command mode, where the user selects items and gives commands with keys, and an edit mode for the text of one item. Enter adds an item below, Alt-Enter above, Shift-Enter a child; Tab and Shift-Tab indent and outdent; ee, F2 or a double-click edits; Escape goes back to the command mode; Shift-Enter in the text is a line break; Alt-Enter in the text splits the item. The list title is not an item.

## Decision
This decision supersedes the modes of ADR-008. The list of rows, one editor for each row on the screen, and one item for each row stay.
- The outline opens in the command mode: one item is selected and there is no text cursor. A click selects an item; a double-click, F2, or e e edits it at that place.
- Command mode: Return adds an item below and edits it, Option-Return above, Shift-Return a child. Return on the note row adds its first child. Tab and Shift-Tab indent and outdent. Up and Down select, with Shift more items; Left and Right collapse and expand; 1 to 9 and 0 collapse and expand to a depth. Delete moves the selected items to the trash.
- Edit mode: Return ends the edit. In an item that Return added, Return adds the next item below; Return or Escape in such an item that is still empty removes it and ends the adding. Escape ends the edit. Shift-Return is a new line; Option-Return splits the item at the cursor. Tab and Shift-Tab indent and outdent also while the user types. Up and Down at the edge of the text go to the next row, and Backspace at the start merges the item into the item above, as in ADR-008.
- The note row is the title of the outline: Return in its text ends the edit and Shift-Return makes a new line of the note.
- The keys are macOS keys: Option where Checkvist uses Alt, and Command-Shift-Up and Down to move as in F012.

## Consequences
The F012 rule "Return at the start adds above, at the end below, in the text splits" goes away; the Outline menu commands stay, and the add commands have no menu key, because Return must stay with the text while the user types.
A click no longer types at once, which ADR-008 wanted: two clicks edit. The tests of F011, F012 and F018 change with this.
Delete in the command mode has no undo yet: the items go to the trash, and the command-line tool can bring them back. Undo across rows is still open (ADR-008).
Not yet from Checkvist: Space for done, hoist with Shift-Right, the two-letter commands other than e e, and the command finder with Shift Shift (the palette does that part).
