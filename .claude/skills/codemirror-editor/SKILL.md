---
name: codemirror-editor
description: The CodeMirror 6 editor of chaoz, as the web client uses it and as the WebEditor engine of the Mac app runs it in a WKWebView (F065). Load before you change how a text note looks or behaves (styles, hidden Markdown, task boxes, code blocks, tables, images, editor commands, keys), before you change the bridge between the page and the Mac app, or before you add a host of the editor.
---

# The CodeMirror editor of chaoz

One editor, two hosts:

| Host | Entry | How it gets the editor |
|---|---|---|
| Web client | `web/app/src/NoteView.svelte` and `OutlineView.svelte` | `createEditor()` from `web/app/src/lib/editor.js`, bundled by Vite |
| Mac app, engine `WebEditor` (ADR-041) | `web/app/src/host/mac.js` | the same `createEditor()`, bundled by `web/app/scripts/build-mac-editor.mjs` into one classic script in a WKWebView |

A change in `editor.js`, `styler.js`, `commands.js` or `editor.css` changes both hosts. Make a
change of the look or the behaviour of a text note there, not in a host.

Text notes of the Mac app use `WebEditor` (ADR-041). The rows of the outline keep the native
engine `TextKit2Editor`. Both sit behind the protocol `NoteEditor` in
`app/ChaozEditor/Sources/ChaozEditor/NoteEditor.swift`. A feature of a text note is built once,
in the web editor. A change of the Markdown rules (`styler.js`) still needs the same change in
`MarkdownStyler.swift`, because the outline rows use it.

## Files

| File | What it holds |
|---|---|
| `web/app/src/lib/editor.js` | `createEditor()`, the extensions, the styler plugin, hidden Markdown, images, tables, the keys, `runCommand`, `continueList`, `fenceStarts`, `measureKeys` |
| `web/app/src/lib/styler.js` | the Markdown styler: style names for the ranges of one line; the same rules as `MarkdownStyler.swift` |
| `web/app/src/lib/commands.js` | the editor commands as text edits; the same edits as `MarkdownCommands.swift` |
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
  3. the same name in `StyleName` of `MarkdownStyler.swift`;
  4. its case in `WebEditor.style(_:)`.
- **Line styles** (headings, code block lines, fences, table lines) must be in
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
  - fonts: `--sans`, `--mono`;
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
- **The outline (F068, `CHAOZ_OUTLINE_ENGINE=web`).** The page also mounts `OutlineView.svelte`
  in place of the editor (`chaoz.openOutline(json)`). The rows come from `outline_json` of the
  FFI, the same JSON as `outline` of web/app/core. Each command goes to the app as the message
  `outlineEdit` with the steps of `outline_edit`, run in one batch of the store. The app is the
  `WebOutlineDelegate`. Because the page is Svelte, `build-mac-editor.mjs` builds it with Vite
  (`publicDir: false`, so `public/index.html` does not replace the page).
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

# The protocol tests and the benchmarks of principle 1 on either engine
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
swift test -c release --package-path app/ChaozEditor --filter "ContractTests|BenchmarkTests"
CHAOZ_EDITOR_ENGINE=web swift test -c release --no-parallel --package-path app/ChaozEditor \
    --filter "ContractTests|BenchmarkTests|WebEditorNativeTests"
# WebEditorNativeTests: through AppKit, not through the page: key events, an input method,
# Edit › Undo, images, paste of a file, Find in Note, and a picture of the editor (it prints the
# path of the PNG)

# The app from the package (quit the installed app first: both use the same store). It uses the
# web engine for notes if the page is built; CHAOZ_EDITOR_ENGINE=textkit takes TextKit 2.
swift run -c release --package-path app/Chaoz
```

Use the toolchain of Xcode (`DEVELOPER_DIR`). With the Command Line Tools, `swift test` cannot find
the macro plugin of Swift Testing. Run the web engine with `--no-parallel`.

## Add a feature to a text note

1. Change `styler.js`, `editor.js`, `commands.js` or `editor.css`. Keep the text the same: show the
   Markdown in a different way, and do not rewrite it.
2. Add a test:
   - a style: `web/app/test/styler.test.mjs`;
   - a command: `commands.test.mjs`;
   - something you click or see: `e2e.mjs`.
3. If you added or renamed a style name, map it in `WebEditor.style(_:)` and `StyleName`.
4. Run `web/app/test.sh` and the `swift test` commands above with `CHAOZ_EDITOR_ENGINE=web`.
5. If you changed the Markdown rules of `styler.js`, make the same change in
   `MarkdownStyler.swift` for the outline rows; `AgreementTests` compares the styler with the core.
