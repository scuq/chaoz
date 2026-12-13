---
id: ADR-043
title: Midnight text is Soft Gray D4D4D4, and the note font is Atkinson Hyperlegible Next by default
status: superseded
date: 2026-12-09
tags: [app, theme, design, web]
superseded_by: ADR-045
files: []
---

## Context
ADR-018 gave the dark theme Midnight the text color Paper #EEEEEE on Pitch Black #080808: a contrast of about 18:1. On 2026-12-09 the owner found the notes hard to read in the Mac app: with so much contrast, light letters glow on black. The owner chose a softer text color and a font made for legibility.

## Decision
This decision replaces ADR-018. All of ADR-018 stays, except:
- Midnight: the text is Soft Gray #D4D4D4 (about 14:1 on Pitch Black, over the AAA level of 7:1), in the editor, the outline, and the lists of the app and the web client.
- The font of the text of notes and outlines is Atkinson Hyperlegible Next by default, in the Mac app and in the web client. The Braille Institute made it so that similar letters (I l 1, O 0, b d) differ. It is under the SIL Open Font License 1.1, and the app and the web client carry it as two variable fonts (upright and italic, weights 200 to 800). IBM Plex Sans, System and Serif stay as choices (F071). A font that a user chose stays.
- IBM Plex Sans stays the font of the interface, and IBM Plex Mono the font of code.
Daylight Noir does not change.

## Consequences
The brand marks in docs/brand keep Paper #EEEEEE: they are not text to read. A new color needs a change of this decision. Users who did not choose a font see Atkinson Hyperlegible Next after the update.
