---
name: codemirror-editor
description: The CodeMirror 6 editor and the outline of chaoz, as the web client uses them and as the WebEditor of the Mac app runs them in a WKWebView (ADR-041, ADR-042). Load before you change how a text note or an outline looks or behaves (styles, hidden Markdown, task boxes, code blocks, tables, images, editor commands, outline commands, keys), before you change the bridge between the page and the Mac app, or before you add a host of the editor.
---

# The CodeMirror editor of chaoz

One editor and one outline, two hosts:

| Host | Entry | How it gets the editor |
|---|---|---|
| Web client | `web/app/src/NoteView.svelte` and `OutlineView.svelte` | `createEditor()` from `web/app/src/lib/editor.js`, bundled by Vite |
| Mac app and iOS app, `WebEditor` (ADR-041, ADR-042, ADR-048) | `web/app/src/host/mac.js` | the same `createEditor()` and `OutlineView.svelte`, bundled by `web/app/scripts/build-mac-editor.mjs` into one classic script in a WKWebView |

A change in `editor.js`, `styler.js`, `commands.js`, `outline.js`, `OutlineView.svelte` or
`editor.css` changes both hosts. Make a change of the look or the behaviour of a text note or an
outline there, not in a host.

The Mac app has no native editor and no native outline: TextKit 2, the Swift styler and the
Swift outliner are gone (ADR-042; they are in the git history before F069). `WebEditor` sits
behind the protocol `NoteEditor` in `app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift`.

## Files

| File | What it holds |
|---|---|
| `web/app/src/lib/editor.js` | `createEditor()`, the extensions, the styler plugin, hidden Markdown, images, tables, the keys, `runCommand`, `continueList`, `fenceStarts`, `measureKeys` |
| `web/app/src/lib/styler.js` | the Markdown styler: style names for the ranges of one line; `fences` pairs the fences |
| `web/app/src/lib/highlight.js` | the colors of the code in a code block: a mode of `@codemirror/legacy-modes` for each language name (F070) |
| `web/app/src/lib/outline.js`, `OutlineView.svelte`, `outlinekeys.js` | the outline: the model with its steps for the store, the view with its keys, the command names |
| `web/app/src/lib/export.js` | Export as Markdown and OPML |
| `web/app/src/lib/commands.js` | the editor commands as text edits |
| `web/app/src/editor.css` | the look: one class `cz-NAME` for each style name, `cz-line-NAME` for a line style |
| `web/app/src/host/mac.js` | the bridge page of the Mac app: `window.chaoz` and the messages to the app |
| `app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift` | the engine of the Mac app that loads the page |
| `app/ChaozEditor/Sources/ChaozEditor/WebEditor/index.html` | the page; `editor.js`, `editor.css` and `fonts/` next to it are built and not in git |

## The rules of the setup

- **Positions are UTF-16 units.** A CodeMirror position is an index into a JavaScript string. So is
  `TextSplice` of the app and `TextChange.splice` of the core. Do not convert.
- **Changes go out as splices.** The update listener sends `[{ at, delete, insert }]` to apply in
  order. A transaction with the annotation `fromStore` is not a change of the user and does not go
  out. Use it for text that comes from the store or the sync (`setText`).
- **Styles come from `styler.js`, one line at a time.** The plugin `styler(hide)` decorates only
  the visible ranges. The only state is the list of fence lines (`fenceField`), which follows each
  edit. A new style needs:
  1. a name in `styler.js`;
  2. a class in `editor.css`;
  3. the same name in `StyleName` of `NoteEditor.swift`;
  4. its case in `WebEditor.style(_:)`.
- **Code blocks (F070).**
  - `fences` gives the fence lines in pairs: a closing fence has the character of the opening
    one (``` or ~~~), at least as many of it, and no info text. So a ~~~ in a ``` block is text.
    `fenceField` pairs them again after an edit of a line that is or was a fence.
  - An indented code block (`indentedCode` in `editor.js`) is a line with four spaces or a tab,
    after an empty line, a heading, a fence or a rule, and not under a list item. It needs the
    lines above it, so it is in `editor.js`, not in the styler of one line.
  - `inCode(state, line)` is true for both kinds. Pass it to `style()` with the fence flag.
  - The language after the opening fence picks a mode in `highlight.js` (`modeOf`). `blockTokens`
    in `editor.js` runs the mode from the top of the block (at most 3,000 lines above the
    viewport) and adds the marks `cz-tok-KIND`: keyword, string, comment, number, atom, def,
    type, builtin, property, tag, meta, inserted, deleted. The colors are `--code-*` in
    `editor.css`. To add a language, import its mode and add its names to `MODES`.
- **Horizontal rules** (`---`, `***`, `___`) get the line style `rule`, which draws a thin line;
  their characters are `syntax`. A rule is no bullet.
- **Line styles** (headings, code block lines, fences, table lines, rules) must be in
  `lineStyles` of `editor.js`, so that the line gets `cz-line-NAME`.
- **Hidden Markdown (ADR-014).** With `hide`, the ranges with the style `syntax` outside the lines of
  the selection become `Decoration.replace({})`, and they are atomic for the cursor. The marks of
  lists, tasks and quotes (`>`) stay, because they show the structure. Up and Down keep the x of
  the cursor (`verticalKeys`). The text never changes: search, copy and save see the Markdown.
- **Hidden Markdown draws, too (F067).** Outside the lines of the selection:
  - a task mark (`- [ ]`, `- [x]`) is a `TaskWidget`, a checkbox that toggles the task with `toggleTaskAt`;
  - a bullet mark is a `BulletWidget` (•);
  - a code block with no cursor in it hides its fences: the top fence is a `FenceWidget` with the language and Copy, and the bottom fence is a thin line.

  Each code block is a box: the line classes `cz-line-fenceOpen`, `cz-line-codeBlock` and `cz-line-fenceClose` get the background `--editor-code`.
- **Widgets.** An image (`imageField`) is a block widget under its line. A table (`tableField` and
  `tableDecorations`) is a block replace widget, except the table with the cursor, which shows its
  text. A widget that changes the text, for example a task box that toggles on a click,
  dispatches a normal transaction. Then the change goes out as a splice, and undo works.
- **The read mode (F100).** `createEditor({ editing })` and `setEditing(on)`. With `editing`
  false the state is read-only and not editable, the Markdown is hidden on each line (the facet
  `readingFacet`, and `openSelection` for tables, the TOC, the tag line and done notes), an image
  line hides its Markdown (`cz-line-imageOnly`), and the format bar and + Tag do not show. A
  task box still toggles: `toggleTaskAt` checks `lockedFacet` (a shared read-only note), not
  `readOnly`. `OutlineView` takes `readMode` (and `setReadMode` for the Mac page); `readOnly`
  there is the share or the read mode, `shared` is the share only. The Mac page has the button
  `.cz-mode` and `chaoz.setEditing`; the app calls `WebEditor.setEditing` when a note opens.
- **Commands** run through `runCommand(view, name)`, with the edit from `commands.js`. Each command
  has `isolateHistory.of("full")`, so it is one step of undo, as in the app. The names are `bold`,
  `italic`, `code`, `strikethrough`, `link`, `heading0` to `heading6`, `task`, `toggleDone`, `quote`,
  `bulletList` and `table`.
- **Return** continues a list or a quote (`continueList`), else does the normal Return.
- **`createEditor` options.**
  - `keys` is a keymap at `Prec.highest`, for the owner: the row keys of the outline, the bridge keys of the Mac app.
  - `extensions` adds more extensions.
  - `reset(text, at, length)` opens a different text with the same settings and a new undo history.
- **The CSP of the web client** needs the nonce in `EditorView.cspNonce`. The page reads it from
  `meta[name="csp-nonce"]`. The Mac page has no CSP, so the nonce is empty.
- **CSS selectors** start with `#app .cm-editor`, so each host page has `<div id="app">`. The
  colors and fonts are CSS variables:
  - colors: `--background`, `--text`, `--editor-secondary`, `--editor-syntax`, `--blood-red`, `--editor-selection`, `--editor-pill`;
  - fonts: `--sans`, `--mono`, and `--note-font` for the text of notes and outlines (the Font
    setting, F071: Lexend by default (ADR-045), Atkinson Hyperlegible Next, IBM Plex Sans, System or Serif; `FONTS` of `settings.js`, `ReadingFont` of the app);
  - reading settings: `--reading-size`, `--reading-height`, `--reading-width`.

  The web client sets them in `app.css` and `settings.js`. The Mac app sets them from `EditorTheme` and `ReadingSettings` in `WebEditor.applyLook()`.

## The bridge of the Mac app

- **Call shape.** The app calls `window.chaoz.NAME(...)` with `callAsyncJavaScript`, and each
  function returns a promise. A result `{ gen, changes, sel }` updates the copy of the text in
  `WebEditor`. `gen` is the number of the open text, so the app drops the changes of a text that
  it already replaced.
- **Messages from the page** go to `webkit.messageHandlers.chaoz` and have a reply:
  - `ready`
  - `state`: the changes and the selection, sent once for each task
  - `key`: Return, Tab, Shift+Tab, Escape, or Backspace at the start
  - `leave`: Up on the first line, or Down on the last line, with `x`
  - `error`

  For `key` and `leave`, the owner of the editor answers. If it does not take the key, the page does the normal thing.
- **Waiting.** `WebEditor.waits` (the default) makes each call wait. It runs the main run loop until the
  page answers.
  - WKWebView answers on the **main queue**, so a call from a block of the main queue never gets its answer. A Task on the main actor, `DispatchQueue.main.async`, and a Swift Testing test on the main actor are such blocks.
  - The app sets `waits = false`: calls go out and the copy is correct at once.
  - The tests run their bodies through `onRunLoop` in `Support.swift`.
- **iOS** (F110, ADR-048) uses the same page and the same `WebEditor.swift`, with no host of its
  own. The AppKit and UIKit parts are behind `#if os(macOS)`. On iOS, `view` is `EditorContainer`
  in `OutlineBar.swift`: the web view, and the bar of outline commands on the top edge of the
  keyboard (`keyboardLayoutGuide`), shown only while an outline shows. The web view does not scroll
  or zoom: the page has the viewport tag and scrolls the editor itself.
- **The page loads again** when its web content process ends (iOS ends it under memory pressure):
  `restore()` gives it the text, the selection, the modes, and the outline from the copy, with the
  same `gen`. `RestoreTests` end the process with SIGKILL. `_killWebContentProcess` of WebKit does
  not tell the navigation delegate.
- **The page is one classic script** (`format: "iife"`). A module script does not load from a file
  address in WKWebView. The fonts are copied next to it and loaded with `@font-face`, because the
  fonts of the app bundle do not reach the web content process.
- **Images** load over the scheme `chaoz-att://file/HASH`: `AttachmentScheme` in `WebEditor.swift`
  reads the file that `attachmentFile` gives. `setImageAddress` in `editor.js` lets a host choose
  the address; `refreshImages()` loads each image again.
- **A pasted or dropped file** goes to the app as the message `attach` (bytes in base64). The
  delegate keeps it and gives the Markdown; `attach` of `createEditor` may return `{ markdown }`.
- **Find in Note** (the menu sends `performFindPanelAction:`) opens the panel of
  `@codemirror/search` through `find(view, action)` of `editor.js`.
- **The page cannot navigate.** The navigation delegate allows only `index.html`, so a dropped
  link or file does not replace the editor.
- **The outline (F068, ADR-042).** Each outline of the Mac app is `OutlineView.svelte` in the
  page, in place of the editor.
  - `chaoz.openOutline(json, item)` shows it, optionally at an item with a match selected.
  - The rows come from `outline_json` of the FFI, the same JSON as `outline` of web/app/core.
  - Each command goes to the app as the message `outlineEdit` with the steps of `outline_edit`,
    run in one batch of the store. The app is the `WebOutlineDelegate`.
  - The message `outlineMode` gives the mode (command or edit), the letters typed so far, and Hide
    Done, for the status line (`WebEditor.outlineMode`).
  - Convert to Outline and back (`textToOutline`, `outlineToText`) and Export (`exportNote`) run in
    the page, with `outline.js` and `export.js`.
  - The Outline menu runs a command of `outlinekeys.js` by its name (`outlineCommand`). The
    outline takes its own keys, so the menu items have no key equivalents.
  - Because the page is Svelte, `build-mac-editor.mjs` builds it with Vite (`publicDir: false`, so
    `public/index.html` does not replace the page).
- **Frames.** A page in a window that does not show (`occlusionState`) gets no
  `requestAnimationFrame`. `chaoz.flush()` runs `view.measure()` and the layout at once, and waits
  for a frame only when `document.visibilityState` is `visible`.

## Build and test

```sh
# The web client: unit tests, the end-to-end test, the benchmarks in Chrome, Firefox, WebKit
web/app/test.sh
node web/app/test/bench-editor.mjs --browsers webkit   # only the editor benchmarks in WebKit

# The page of the Mac engine (run after each change in web/app/src)
node web/app/scripts/build-mac-editor.mjs

# The protocol tests, the tests through AppKit, and the outline on a real store
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
swift test -c release --no-parallel --package-path app/ChaozEditor \
    --filter "ContractTests|WebEditorNativeTests|WebOutlineTests"
# WebEditorNativeTests: through AppKit, not through the page: key events, an input method,
# Edit › Undo, images, paste of a file, Find in Note, and a picture of the editor (it prints the
# path of the PNG). WebOutlineTests: keys, convert, export, and a match in an item.
# BenchmarkTests and the outline benchmarks need a window that shows (the screen on).

# The app from the package (quit the installed app first: both use the same store)
swift run -c release --package-path app/Chaoz
```

Use the toolchain of Xcode (`DEVELOPER_DIR`). With the Command Line Tools, `swift test` cannot find
the macro plugin of Swift Testing. Run the tests with `--no-parallel`.

## Add a feature to a text note

1. Change `styler.js`, `editor.js`, `commands.js` or `editor.css`. Keep the text the same: show the
   Markdown in a different way, and do not rewrite it.
2. Add a test:
   - a style: `web/app/test/styler.test.mjs`;
   - a command: `commands.test.mjs`;
   - an outline command: `outline.test.mjs`;
   - something you click or see: `e2e.mjs`.
3. If you added or renamed a style name, map it in `WebEditor.style(_:)` and `StyleName`.
4. Run `node web/app/scripts/build-mac-editor.mjs`, `web/app/test.sh`, and the `swift test`
   command above.
