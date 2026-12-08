---
id: F070
title: Code colors, ~~~ and indented code blocks, bold italic, and horizontal rules in text notes
status: done
phase: P02
tags: [editor, markdown]
decisions: []
files: [web/app/src/lib/styler.js, web/app/src/lib/highlight.js, web/app/src/lib/editor.js, web/app/src/lib/rowtext.js, web/app/src/lib/preview.js, web/app/src/editor.css, web/app/src/host/mac.js, web/app/package.json, web/app/test/styler.test.mjs, web/app/test/e2e.mjs, app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift, app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, mcp/src/guide.md, .claude/skills/codemirror-editor/SKILL.md]
---

## Goal
Text notes show more of Markdown in both clients (one editor, ADR-041): colors of the code in a code block by its language, code blocks with ~~~ fences and with an indent of four spaces, ***bold and emphasis*** together, and horizontal rules.

## Requirements
- The language after the opening fence colors the code (keywords, strings, comments, numbers, types) in the colors of the theme, light and dark; an unknown language stays plain.
- ~~~ fences open and close code blocks; a fence closes only a block of its character, with at least as many of it, and no info text.
- Lines indented by four spaces after an empty line are a code block, but not under a list item.
- ***text*** and ___text___ are bold and emphasis.
- ---, *** and ___ (three or more, with spaces) are a horizontal rule: a thin line, also with hidden Markdown; a rule is no bullet.
- The text does not change. The outline rows, the preview, the Mac app (StyleName rule) and the MCP guide follow.

## Acceptance
Met on 2026-12-08: styler.test.mjs covers ***both***, rules, ~~~ fences and their pairs, and the colors of code; e2e.mjs in Chrome, Firefox and WebKit shows the tokens of js and py blocks, a ~~~ block, an indented code block, bold italic and one rule with hidden Markdown; the editor benchmarks in WebKit pass; web/app/test.sh, cargo test and the Swift tests pass; the MCP guide names the new Markdown.
