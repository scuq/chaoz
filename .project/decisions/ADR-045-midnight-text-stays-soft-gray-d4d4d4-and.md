---
id: ADR-045
title: Midnight text stays Soft Gray D4D4D4, and the note font is Lexend by default, with a plain zero
status: accepted
date: 2026-12-13
tags: [app, theme, design, web]
superseded_by:
files: []
---

## Context
ADR-043 made Atkinson Hyperlegible Next the default font of notes. On 2026-12-13 the owner found it good to read, but did not want its slashed zero (0 with a / through it). The font has no zero without the slash: its only alternate is a tabular zero, also slashed.

## Decision
This decision replaces ADR-043. All of ADR-043 stays, except:
- The font of the text of notes and outlines is Lexend by default, in the Mac app, the web client and the PDF export. Lexend was made for easy reading, has round open shapes close to Atkinson, and a plain zero. It is under the SIL Open Font License 1.1; the app and the web client carry it as one variable font (weights 100 to 900). It has no italic: the browser slants it.
- Atkinson Hyperlegible Next stays as a choice, with IBM Plex Sans, System and Serif. A font that a user chose stays.

## Consequences
Users who did not choose a font see Lexend after the update. Italic text in Lexend is a slanted upright, not a true italic. A zero and a capital O differ less than in Atkinson; code stays in IBM Plex Mono, where they differ.
