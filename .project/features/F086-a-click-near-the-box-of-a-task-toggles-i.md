---
id: F086
title: A click near the box of a task toggles it and does not show the Markdown
status: done
phase: P01
tags: [editor]
decisions: [ADR-014]
files: [web/app/src/lib/editor.js, web/app/src/editor.css, web/app/test/e2e.mjs]
---

## Goal
With hidden Markdown, a click near the box of a task (on the box, in the gap to the text, or left of the box on its line) toggles the task. Before, a click that missed the small box put the cursor on the line, and the line showed its Markdown.

## Requirements

## Acceptance
Met on 2026-12-12: e2e.mjs in Chrome, Firefox and WebKit clicks in the gap between the box and the text; the task toggles and the line keeps its hidden Markdown. The whole box and the line left of it take the click. WebEditorNativeTests pass.
