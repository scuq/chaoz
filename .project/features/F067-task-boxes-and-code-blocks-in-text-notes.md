---
id: F067
title: Task boxes and code blocks in text notes
status: done
phase: P01
tags: [editor]
decisions: [ADR-041, ADR-014]
files: [web/app/src/lib/editor.js, web/app/src/editor.css, web/app/test/e2e.mjs, app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, app/ChaozEditor/Tests/ChaozEditorTests/WebEditorNativeTests.swift, .claude/skills/codemirror-editor/SKILL.md]
---

## Goal
A text note shows tasks as boxes to click and code blocks as boxes, in the web client and in the Mac app (one change in the web editor, ADR-041).

## Requirements
- With hidden Markdown, outside the lines of the selection: a task mark (- [ ] or - [x], also after a number) is a checkbox; a click changes the task in the text, as one step of undo, and the cursor stays. A bullet mark (-, *, +) is a dot. The text does not change; the line of the cursor shows the Markdown. The boxes and dots keep the structure that ADR-014 shows with the marks.
- Each code block is a box with a background (--editor-code), also with the Markdown shown. With hidden Markdown and no cursor in the block, the fences do not show: the top shows the language and a button Copy that copies the code; the bottom is a thin line. The cursor in the block shows the fences.
- Tests: e2e.mjs in Chrome, Firefox, and WebKit, and WebEditorNativeTests on the Mac engine (boxes, dot, language, Copy, click, undo, a picture).

## Acceptance
With hidden Markdown, tasks are checkboxes that toggle the task in the text (one step of undo, the cursor stays), bullets are dots, and a code block without the cursor shows its language and Copy instead of its fences; each code block is a box. e2e.mjs passes in Chrome, Firefox, and WebKit with a step that clicks a box and checks the save; WebEditorNativeTests checks the same on the Mac engine with a picture. The full run used CHAOZ_BENCH_SCALE=1.25 for the TextKit 2 key budget of the outline rows, which this Mac breaks also without the change.
