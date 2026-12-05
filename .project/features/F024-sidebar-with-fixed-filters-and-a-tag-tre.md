---
id: F024
title: Sidebar with fixed filters and a tag tree
status: planned
phase: P01
tags: [app, core, design]
decisions: []
files: []
---

## Goal
The owner can browse notes without a search: fixed filters and the tags of the notes in a sidebar.

## Requirements
- Fixed filters: All Notes, Untagged, Todo (notes with open tasks), Today, Pinned, Archive, Trash.
- A tag tree from the #tags in the note texts, nested at /; the core derives it on save (like the subitems of ADR-002) and the app reads it through the FFI.
- A click on a filter or tag filters the note list; the sidebar can hide (View menu).
- Pin, archive, and trash are fields of a note in the core (ADR-004 fields).

## Acceptance
