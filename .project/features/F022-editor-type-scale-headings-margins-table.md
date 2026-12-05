---
id: F022
title: Editor type scale: headings, margins, tables, tag pills
status: planned
phase: P01
tags: [app, editor, design]
decisions: [ADR-014, ADR-018]
files: []
---

## Goal
A note reads like a typeset page: the heading levels differ clearly in size, the text column has wide margins, and Markdown tables and #tags render.

## Requirements
- Heading sizes H1 about 1.9x, H2 1.5x, H3 1.25x the body size, bold, in the accent color of the theme (ADR-018), with space above and below.
- A text column of limited width, centered, with an inset of at least 48 pt in the window.
- A Markdown table renders as a grid with a header row and cell borders; the cursor row shows the raw Markdown (ADR-014).
- A #tag renders as a pill in a dim fill; nested tags (#a/b) too.
- Body, bold, italic, code, and links keep the colors of the theme.

## Acceptance
