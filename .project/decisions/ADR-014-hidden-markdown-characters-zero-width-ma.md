---
id: ADR-014
title: Hidden Markdown characters: zero-width marks outside the cursor line, shown on it
status: superseded
date: 2026-12-04
tags: [editor, app]
superseded_by: ADR-042
files: [app/ChaozEditor/Sources/ChaozEditor/TextKit2Editor.swift]
---

## Context
Principle 6 asks for an option that hides the Markdown characters. ADR-006 said that the option needs its own spike (F007).
TextKit 2 has no glyph hook to hide characters, as TextKit 1 had. The spike on 2026-12-04 tested the common method: the marks stay in the text, and outside the line of the cursor the styler gives them a font of 0.01 points and no color. The line of the cursor shows them.
Measured in release on the reference Mac, with a note of 100,000 words, the option off and on: open at the start 6.4 and 7.2 ms median; open in the middle 8.6 and 10.0 ms; Down to the next line 0.4 and 0.8 ms median, 3.8 ms p99; a key in a normal line 2.3 and 2.2 ms p99; a key in a paragraph of 2,000 words 14.7 and 15.2 ms p99. Each is inside the budgets of principle 1.
The text, the changes for the save, and undo do not change with the option.
A problem: Up and Down pick the character by its x in the line with hidden marks, then the marks show and the text moves. The cursor jumped 73 points to the side. The editor now keeps the x where a run of Up and Down started and puts the cursor at that x again after the line shows its marks: 0.5 points.

## Decision
The option ReadingSettings.hidesMarkdown hides the marks of bold, italic, strikethrough, code, links (the brackets and the URL), wiki links, and headings outside the lines that the selection touches. The marks of lists, tasks, and quotes stay, because they show the structure.
A hidden mark stays in the text with a font of 0.01 points and no color. The text, the save, search, and copy see the Markdown as it is.
When the selection goes to a different line, the editor styles the old and the new line again, and only them.
With the option on, Up and Down keep the x where a run of them started, measured in the line as it shows after its marks appear.
The option is off by default. The app shows it in the reading settings (F009).

## Consequences
The option costs about 1 ms on open and less than 1 ms on a change of line, and nothing on typing.
A click on a line with hidden marks puts the cursor by the hidden layout; then the marks show and the text to the right of the click moves. Bear and Typora have the same behaviour. If the trial of phase 1 shows a problem, the click can use the same correction as Up and Down.
VoiceOver reads the hidden marks, because they are in the text.
A different editor engine must hide the marks with the same rules; the styler gives the same style names to each engine (ADR-006).
The test HideMarkdownSpikeTests checks that the text stays and that the cursor keeps its x, and prints the times.
