---
id: F069
title: Remove TextKit 2 and the Swift outliner: the Mac app uses the web editor and the web outline
status: done
phase: P02
tags: [editor, app, outline]
decisions: [ADR-042]
files: [app/ChaozEditor/Sources/ChaozEditor/, app/ChaozEditor/Tests/ChaozEditorTests/, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/ChaozShared/Sources/ChaozShared/NoteParts.swift, app/Chaoz/Tests/ChaozAppTests/, web/app/src/host/mac.js, web/app/src/OutlineView.svelte, README.md, .claude/skills/codemirror-editor/SKILL.md, .project/config, .github/workflows/app.yml]
---

## Goal
The Mac app uses only the editor and the outline of the web client (ADR-042): TextKit 2, the Swift styler and commands, and the Swift outliner go, and the code has one path for text notes and outlines.

## Requirements
- Remove TextKit2Editor, MarkdownStyler, MarkdownCommands and the Swift outliner (Outliner, RowList, OutlineModel, OutlineExport, LetterCommands) with their tests; StyleName moves to NoteEditor.swift and NoteParts stays.
- The app always uses WebEditor for text notes and outlines; CHAOZ_EDITOR_ENGINE and CHAOZ_OUTLINE_ENGINE go.
- Convert to Outline and back, Export as Markdown and OPML, and a search match in an item work through the page.
- The Outline menu runs the commands of the web outline; the status line shows its mode, its pending letters and Hide Done.
- The tests, CI, the test command of pmm, README and the skill name one engine.

## Acceptance
Met on 2026-12-08: TextKit2Editor, MarkdownStyler, MarkdownCommands and the Swift outliner are gone with their tests; the app always uses WebEditor for text notes and outlines. WebOutlineTests pass for keys, Convert to Outline and back, Export as Markdown and OPML, a match in an item, the Outline menu, Command-Z and the mode for the status line; ContractTests, WebEditorNativeTests, the app tests, web/app/test.sh and cargo test pass. CI, the pmm test command, README and the skill name one engine.
