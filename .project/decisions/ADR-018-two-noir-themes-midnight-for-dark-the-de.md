---
id: ADR-018
title: Two noir themes: Midnight for dark, the default, and Daylight Noir for light
status: superseded
date: 2026-12-05
tags: [app, theme, design]
superseded_by: ADR-043
files: []
---

## Context
ADR-017 gave the dark theme the six colors of the visual identity, and made a light theme from the same six colors. On 2026-12-05 the owner gave a separate palette for the light theme, Daylight Noir: Paper #FAF9F6, Canvas #F4F3EF, Sidebar #EAE9E5, Black Ink #141414, Graphite #333333, Ash #777672, Blood Red #C91C2B, Noir Yellow #D4AB28, Highlight #F1E5B4. The dark theme is now called Midnight. Its colors stay as in ADR-017: Pitch Black #080808, Graphite #171717, Paper #EEEEEE, Ash #808080, Blood Red #E52232, Noir Yellow #E8C547.
In the mockup of the owner, highlighted text has a Highlight background with Black Ink text in light, and a dark olive background with yellow text in dark. Dates and done tasks are Ash.

## Decision
This decision replaces ADR-017.
Midnight, the dark theme and the default:
- Background Pitch Black, sidebar and panels Graphite #171717, text Paper #EEEEEE, secondary text Ash #808080, Markdown characters #4A4A4A.
- Accent Blood Red #E52232. Found text: Noir Yellow #E8C547 at 35% over the background.
Daylight Noir, the light theme:
- Editor background Paper #FAF9F6, palette and other panels Canvas #F4F3EF, sidebar Sidebar #EAE9E5, selected row #DCDBD6 (a mix of Sidebar and Ash).
- Text Black Ink #141414. In the editor, secondary text Ash #777672 and Markdown characters #A9A8A3 (a mix of Ash and Sidebar).
- Small secondary text in lists (11 to 12 pt) is #55544F, a mix of Ash and Black Ink: Ash has a contrast of 4.3:1 on Paper and 3.7:1 on Sidebar, less than 4.5:1.
- Accent Blood Red #C91C2B. Found text: background Highlight #F1E5B4 with the normal text color.
Both themes:
- Blood Red is the one accent of principle 6: the cursor, links, tags, task marks, and the mark of the selected row.
- The color of found text is the text selection, so a note opened from a search shows its match in it.
- The selected row of a list is a lighter or darker gray than its list, with a bar of Blood Red at the leading edge, and keeps the text colors of the theme.
- The Theme setting is Dark by default. Light and System stay available.

## Consequences
Principle 6 stays: the interface is grayscale with selective color; the yellow colors are only for found and highlighted text, not for controls.
Noir Yellow #D4AB28 of Daylight Noir has no use in the app yet; it is for marks of the identity, such as the bar under the wordmark.
A new color needs a change of this decision.
Status colors for states that need attention must not be Blood Red or a yellow alone; they also need a label and an icon (principle 6).
System controls such as checkboxes and sliders keep the accent color of macOS until the app has an asset catalog with an AccentColor.
