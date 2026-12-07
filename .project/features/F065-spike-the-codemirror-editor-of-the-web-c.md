---
id: F065
title: Spike: the CodeMirror editor of the web client as the editor engine of the Mac app
status: done
phase: P01
tags: [editor, app, spike]
decisions: [ADR-041, ADR-014, ADR-010]
files: [app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, app/ChaozEditor/Sources/ChaozEditor/WebEditor/, app/ChaozEditor/Package.swift, app/ChaozEditor/Tests/ChaozEditorTests/, web/app/src/host/mac.js, web/app/src/lib/editor.js, web/app/scripts/build-mac-editor.mjs, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, scripts/build-app.sh, .claude/skills/codemirror-editor/SKILL.md]
---

## Goal
Find out with numbers if the editor of the web client (CodeMirror 6 in a WKWebView) can replace TextKit 2 as the editor engine of text notes in the Mac app, so that a feature of a text note (task boxes, code blocks) is built once for both clients. The engine sits behind the protocol NoteEditor (ADR-006) and must pass its tests and benchmarks.

## Requirements
- A second engine WebEditor behind NoteEditor, with the page web/app/src/host/mac.js that uses createEditor of web/app/src/lib/editor.js, built by web/app/scripts/build-mac-editor.mjs.
- The tests of the protocol (ContractTests) and the benchmarks of principle 1 (BenchmarkTests) run on either engine: CHAOZ_EDITOR_ENGINE=web.
- The app can use it for the note editor: CHAOZ_EDITOR_ENGINE=web swift run -c release --package-path app/Chaoz (the sandbox keeps the defaults of the installed app from the Terminal). The rows of the outline keep TextKit 2.
- The skill .claude/skills/codemirror-editor describes the setup of the editor and the bridge.
- The owner checks by hand in the app: input methods (for example Japanese), dictation, the spelling check, Writing Tools, VoiceOver, Services, and Edit › Undo.
- Not in the spike: attachments and images in WebEditor, an editor for each outline row.

Results on 2026-12-07, reference Mac (macOS 27.2), release build, the note of 100,000 words of BenchmarkTests, through the protocol and the bridge:
- Open at the start: TextKit 2 median 7.9 ms, p99 27.5 ms; WebEditor median 13.8 ms, p99 19.2 ms (budget 50 ms).
- Open in the middle: TextKit 2 median 16.4 ms, p99 21.5 ms; WebEditor median 17.5 ms, p99 34.5 ms.
- A key in a paragraph of 2,000 words: TextKit 2 median 15.1 ms, p99 16.2 to 17.9 ms, which breaks the budget of 16 ms also without this change; WebEditor median 2.7 ms, p99 9.4 ms.
- WebKit of Playwright (bench-editor.mjs, real key events): open 18 to 25 ms, a key 3 to 4 ms, the same with hidden Markdown.
- A cold WebEditor (a new WKWebView until the page is ready) costs 100 to 250 ms: the app must make it early and keep it.
- ContractTests: all 8 pass on WebEditor. manySmallEditorsCanBeOpenAtOnce is off for WebEditor: one WKWebView for each outline row is too heavy.

Findings:
- WKWebView answers on the main queue. A synchronous call from a block of the main queue (a Task on the main actor) never gets its answer. The tests run their bodies from a run-loop block; the app uses WebEditor with waits = false. A real switch needs a NoteEditor protocol that does not wait.
- A window that does not show gets no animation frames, so the benchmarks measure the work and the layout before the frame, as the web benchmarks do.
- The fonts of the app bundle do not reach the web content process: the page loads them with @font-face.
- The Swift styler and commands go away only if the outline rows also move into the web view; else they stay for the rows.
- WebEditorNativeTests (2026-12-08), through AppKit: real key events type and continue a list; the marked text of an input method composes and commits (にほん to 日本), and the asynchronous firstRect that input methods use puts the candidate window at the cursor (the synchronous firstRect of WKWebView gives an empty rectangle); Edit › Undo and Redo through the responder chain reach CodeMirror as historyUndo; a picture of the editor shows the theme, the fonts, and the styles. The accessibility tree of the page is not readable in the process: VoiceOver stays a check by hand, with dictation, Writing Tools, the spelling check, and Services.

## Acceptance
The engine WebEditor runs the web editor behind NoteEditor and passes all 8 ContractTests, the BenchmarkTests of principle 1 (open 13.8/17.5 ms median, a key 2.7 ms median, 9.4 ms p99), and WebEditorNativeTests (key events, input method with the candidate window at the cursor, Edit › Undo and Redo, a picture). The results and findings are in Requirements; the decision is ADR-041. The owner dropped VoiceOver from the checks. The full run used CHAOZ_BENCH_SCALE=1.25, because TextKit 2 breaks its key budget on this Mac also without this change (p99 16.2 to 17.9 ms).
