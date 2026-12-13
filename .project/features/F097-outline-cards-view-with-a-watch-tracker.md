---
id: F097
title: Outline cards view with a Watch Tracker preset
status: done
phase: P02
tags: [app, web, outliner, design]
decisions: []
files: [web/app/src/OutlineView.svelte, web/app/src/OutlineCards.svelte, web/app/src/lib/cards.js, web/app/src/lib/editor.js, web/app/src/NoteView.svelte, web/app/src/host/mac.js, web/app/test/cards.test.mjs, web/app/test/e2e.mjs, sync/tests/client.rs, app/ChaozEditor/Tests/ChaozEditorTests/WebOutlineTests.swift, README.md]
---

## Goal
Add a Cards view for outline notes. The Watch Tracker preset uses posters and season summaries to show what to watch next.

## Requirements
- Add a per-note View control. Keep Outline as the default for existing notes. Remember the selected view when the note opens again.
- Use the same items and task states in both views. Keep outline editing and keyboard commands available in Outline.
- Let the user assign a cover to a card item from a pasted or dropped image. Use the existing note attachment storage and sync. Show a readable card when the cover is absent or unavailable.
- Use a stacked list of cards with optional covers and expandable details. Keep the card layout reusable for collections such as books or games.
- In the Watch Tracker preset, show TV series and movies in separate sections. Each series card shows its title, platform, and next unwatched season when known.
- Show watch progress and release status separately. Use a checkmark for watched seasons and text labels for release states such as Available, Releasing weekly, or Announced.
- Put fully watched series in a collapsed section. Expand a series to see seasons, episode counts, release dates, regional availability, and source notes when present. Give each movie a watched toggle.
- Apply the preset to an existing tracker through an explicit action. Use its section, title, and season hierarchy. Keep details that the preset cannot map accessible through the original outline.

## Acceptance
Criteria for completion.

- Open an existing tracker and select Watch Tracker. Reopen the note. It opens in that view with the TV series and movies.
- Assign a poster to a series and open the synced note on another device. The cover belongs to the same series. A series without a cover still shows its summary.
- Mark a season as watched in Outline. Watch Tracker shows the new task state. Toggle a movie in Watch Tracker. Outline shows the new task state.
- A series with both a watched season and a future season shows each state separately. The fully watched section starts collapsed and can expand to show its series.
- After you switch between views, the note keeps its item order, text, and task states. The cards remain readable at narrow widths with long titles and missing release details.
- The Chrome and WebKit suites passed. At a narrow viewport, the tracker shows the next season, saves a cover, and opens in the selected view after reload. A movie toggle writes the same task state that Outline shows.
- The native macOS tests passed. WKWebView keeps the selected view and writes the movie task state through the Swift bridge. The outline keyboard commands still work.
- The attachment sync test passed. The second device receives the cover bytes and the reference on the same outline item.
