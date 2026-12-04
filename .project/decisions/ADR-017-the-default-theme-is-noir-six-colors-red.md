---
id: ADR-017
title: The default theme is noir: six colors, red for the accent and yellow for found text
status: superseded
date: 2026-12-05
tags: [app, theme, design]
superseded_by: ADR-018
files: []
---

## Context
Principle 6 asks for a light and a dark theme in grayscale, with one accent for active controls, and names the selective color of Sin City as the reference. The first themes of F009 used a blue accent and a warm white.
On 2026-12-05 the owner gave the visual identity of chaoz: the wordmark, the logo, and six colors. Pitch Black #080808, Graphite #171717, Paper #EEEEEE, Ash #808080, Blood Red #E52232, Noir Yellow #E8C547. The identity shows red with "Capture everything" and yellow with "Find anything". The owner asked for this palette in the default theme.

## Decision
The themes use only the six colors of the identity, and grays mixed from them.
- Dark theme, the default: background Pitch Black, sidebar and panels Graphite, text Paper, secondary text Ash (contrast 5.2:1).
- Light theme: background Paper, text Pitch Black, sidebar a darker gray mixed from Paper and Ash. Secondary text is #555555, mixed from Ash and Pitch Black, because Ash on Paper has a contrast of only 3.4:1.
- Blood Red is the one accent of principle 6: the cursor, links, tags, task marks, and the mark of the selected row.
- Noir Yellow is the color of found text: the text selection, so a note opened from a search shows its match in yellow.
- The selected row of a list is a lighter gray with a bar of Blood Red at the leading edge, and keeps the text colors of the theme.
- The Theme setting is Dark by default. Light and System stay available.

## Consequences
Principle 6 stays: the interface is grayscale with selective color; Noir Yellow is a second color, but only for found text, not for controls.
A new color needs a change of this decision.
Status colors for states that need attention must not be Blood Red or Noir Yellow alone; they also need a label and an icon (principle 6).
System controls such as checkboxes and sliders keep the accent color of macOS until the app has an asset catalog with an AccentColor.
