---
id: F022
title: Editor type scale: headings, margins, tables, tag pills
status: done
phase: P01
tags: [app, editor, design]
decisions: [ADR-014, ADR-018]
files: [app/ChaozEditor/Sources/ChaozEditor/MarkdownStyler.swift, app/ChaozEditor/Sources/ChaozEditor/TextKit2Editor.swift, app/ChaozEditor/Tests/ChaozEditorTests/TypeScaleTests.swift, app/ChaozEditor/Tests/ChaozEditorTests/AgreementTests.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, README.md]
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
Headings H1 to H3 are 1.9x, 1.5x, and 1.25x the body size, bold, in Blood Red, with space above and below. The editor has an inset of at least 48 pt and a centered column (default 80 characters). A Markdown table renders as a grid with a bold header on a fill, aligned columns (TypeScaleTests checks the pipes of each row at the same x), and hidden pipes; the row of the cursor shows its Markdown. #tags and #a/b show as pills. The owner checked it on 2026-12-05. Known gap: the cursor row of a table loses its top grid line. The test suite passes.
