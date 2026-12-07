---
id: ADR-041
title: Text notes in the Mac app use the editor of the web client in a WKWebView
status: accepted
date: 2026-12-08
tags: [editor, app]
superseded_by:
files: []
---

## Context
ADR-006 made TextKit 2 the editor engine of the Mac app, behind the protocol NoteEditor, so that a different engine can replace it. The web client has its own editor, CodeMirror 6 with the same styler and commands in JavaScript (F053). So each feature of a text note, such as task boxes and code blocks, must be built twice, and the two stylers can disagree.
The spike F065 ran the web editor in a WKWebView behind NoteEditor (the engine WebEditor) on 2026-12-07 and 2026-12-08 on the reference Mac. It passed all 8 tests of the protocol and the benchmarks of principle 1: open a note of 100,000 words at its start 13.8 ms median, 19.2 ms p99; in the middle 17.5 ms, 34.5 ms (budget 50 ms); a key in a paragraph of 2,000 words 2.7 ms median, 9.4 ms p99 (budget 16 ms). TextKit 2 took 15.1 ms median and 16.2 to 17.9 ms p99 for the key, over its budget.
Tests through AppKit passed: key events, the marked text and the candidate window of an input method, and Edit › Undo and Redo. The owner does not need VoiceOver now.
Costs found: a new WKWebView needs 100 to 250 ms; WKWebView answers on the main queue, so a call that waits for the page cannot run from a block of the main queue; the fonts of the app must be loaded by the page; one WKWebView for each row of the outliner is too heavy.

## Decision
This decision replaces ADR-006 and keeps its boundary: the rest of the app uses the editor only through the protocol NoteEditor, and an engine must pass its tests and benchmarks.
The editor of a text note in the Mac app is the editor of the web client (web/app/src/lib/editor.js) in a WKWebView: the engine WebEditor. A feature of a text note is built once, in the web editor, and both clients get it.
The rows of the outliner keep TextKit 2 (TextKit2Editor) until a different decision moves the outline.
The app makes the WKWebView of the editor early and keeps it for the life of the window.
The calls of the app to the editor do not wait for the page: WebEditor keeps a copy of the text and the selection, and the page sends each change as splices with the number of the open text. Only the tests wait.
The page is built from web/app/src/host/mac.js into the resources of ChaozEditor by web/app/scripts/build-mac-editor.mjs, in each build of the app and in CI.
The skill .claude/skills/codemirror-editor describes the setup.

## Consequences
Task boxes, code blocks and other features of text notes are built once, in JavaScript, and tested in web/app and through the protocol.
The Swift styler and commands stay for the rows of the outliner, so a change of the Markdown rules still needs both stylers and the agreement test.
The app needs Node.js to build, and the build of the app runs the build of the page.
Attachments and images must work in WebEditor before it becomes the default: the page asks the app for the bytes of an image, and a pasted file goes to the delegate.
ADR-014 stays for TextKit 2; the web editor hides the same characters with its own method.
VoiceOver, dictation, Writing Tools and the spelling check are checked by hand in the trial of the switch; a failure of one of them is a new decision.
