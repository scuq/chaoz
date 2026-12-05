---
id: ADR-029
title: The note is the unit of sync, sharing, and versions
status: accepted
date: 2026-12-05
tags: [core, sync, item, server]
superseded_by:
files: []
---

## Context
Users share notes, read-only or read-write, and the owner asked for versions of a note (2026-12-05). Until now one store was one tree of one person, and ADR-004 merged all moves of that tree on the devices only. With sharing, the server must know for each change which note it belongs to and if the sender can write that note. ADR-021 made pin and archive fields of a note, but two users of one shared note do not want the same pin.

## Decision
- A note is a top-level item with its items, its text, and its attachments (ADR-002, ADR-023). The note is the unit of sync, of rights, and of versions. An item below a note is never shared alone.
- Each note has one owner and members. A member has the role read or write. The owner shares a note with a user by name, changes a role, and removes a member. A member can leave. Only the owner moves a shared note to the trash.
- Each change carries the id of its note. The server takes a change only if the sender can write the note. If not, it refuses the change, and the client takes the change back and shows the note as read-only. The app does not let the user edit a read-only note.
- An item moves between two notes only if the sender can write both notes.
- The merge of ADR-004 stays, on each client and now also on the server. The server decides rights, not the order of changes.
- Personal data is not part of the note: pin, archive, and the place of a note in the list belong to one user and sync only between the devices of that user. Tags are in the text and are shared.
- A version is a point in the history of one note, with the author (user, device, or agent), the time, and a short summary. The server makes a version after each pause in the edits of one author, before and after each change set of an agent, and on the command Save Version.
- The user sees the versions of a note, reads one, compares two, and restores one. A restore is a new change that makes the note equal to the old version, so it merges and can be undone.
- The server keeps all versions for 30 days and then one for each day. The operator can change the limits.

## Consequences
The core must tag each operation with its note and must split personal fields from shared fields: this changes the item format before the first sync, so it comes first in phase 3. ADR-021 keeps its index of tags and tasks, and pin and archive become personal data. The sentence of ADR-004 that all merges happen on the devices no longer holds. The server can end the access of a member at once, because it checks each change and each read. A member keeps the copy that the device already has. Version history needs the server. Search on the server must filter by the notes that the user can read. Undo of an agent change is a restore of the version before it.
