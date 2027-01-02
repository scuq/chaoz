# chaoz

<img src="docs/brand/wordmark-outlined.svg" alt="chaoz: bring order to chaoz." width="480">

## BLUF

chaoz is a notepad and an outliner for macOS, iPhone, and iPad on one fast store, with a command-line tool, a server, and a web client.
The notepad, the outliner, the command-line tool, and the server (sync, sharing, versions, and MCP endpoints for AI agents) work.
The web client under `/app` has the note list, the editor, and the outline on its own store, and syncs with the server.
The iOS app installs through TestFlight and syncs with the server.
Build the core and the app as Build and test says, then run the app.

## Description

chaoz is one fast store for the notes, outlines, tickets, and drawings of one person who is not organized.
The first scope is a notepad and an outliner for macOS, on a core in Rust.
Read [docs/principles.md](docs/principles.md) for the plan and the principles, and [docs/research.md](docs/research.md) for the model tools.
[CHANGELOG.md](CHANGELOG.md) tells what changed in each release.
[docs/dependencies.md](docs/dependencies.md) lists each image, library, and tool with its version, and `scripts/deps.py check` finds newer and vulnerable versions.

| | A text note | An outline |
|---|---|---|
| macOS app | <img src="docs/screenshots/main-dark.png" alt="The app: the sidebar, the note list, and a note with headings, tasks, and tags." width="400"> | <img src="docs/screenshots/outline-dark.png" alt="The app: a note as an outline with groups, tasks, and done tasks, in the command mode." width="400"> |
| Web client | <img src="docs/screenshots/web-main-dark.png" alt="The web client: the sidebar, the note list, and the same text note." width="400"> | <img src="docs/screenshots/web-outline-dark.png" alt="The web client: the same outline, in the command mode." width="400"> |

The pictures show the example notes in the dark theme, which is the default.
`scripts/screenshots.sh` makes them again from `docs/screenshots/examples.json`.

## Status

All features of phase 1 (notepad), phase 2 (outliner), and phase 3 (server) are complete and pass their tests.
Each phase waits for the trial of the owner that [docs/principles.md](docs/principles.md) gives.
The core is in [core/](core/): the store, the merge of changes from many devices, the search, and the help requests.
The interface for the apps is in [ffi/](ffi/), and the Swift package that wraps it is in [app/ChaozCore/](app/ChaozCore/).
The macOS app is in [app/Chaoz/](app/Chaoz/) and the command-line tool in [cli/](cli/).
The server is in [server/](server/): the accounts, the sync, the attachments, the shares, the versions, and the MCP endpoints.
The sync client is in [sync/](sync/): the app and the command-line tool sign in through the browser and sync in the background.
The MCP tools are in [mcp/](mcp/), for the server and for `chaoz mcp`.

The web client is in [web/app/](web/app/) (phase 4, F048).
The server serves it under `/app`, and it runs the core as WebAssembly in a worker of the browser.
It has the views, the tags, the note list, and the editor with Markdown styled while you type.
A note with items shows as an outline with the keys of the app: the command mode and the edit mode, the letters, collapse, focus, tasks, undo, copy and paste as Markdown, and the export to Markdown and OPML (F058 to F060).
It signs in to the server as a device and syncs as the app does (F054), and it has the search and the palette (F055).
It runs with persistent storage or as an installed web app (ADR-036): in Safari and Chrome the user must install it first. Several tabs of one browser share the store (F050).
[web/spike/](web/spike/) has the benchmark runners for the browsers and the spike of the editor.

These parts have no test with real clients:

- Claude, ChatGPT, Claude Desktop, and Claude Code as agents.
- The windows and menu items of the app for AI endpoints, help requests, and Undo AI Change.
- A server on the internet behind a reverse proxy, other than the Docker test with Traefik.

The tests of phase 3 ran with a 10% higher budget for the editor benchmarks (`CHAOZ_BENCH_SCALE=1.1`), because the Mac was under load.

## Build and test

You need Rust 1.90 or later. For the Swift package, you need Xcode 27 on a Mac with Apple silicon.

```sh
cargo test --workspace
scripts/build-swift-core.sh
swift test --package-path app/ChaozCore
scripts/test-ios.sh app/ChaozCore ChaozCore   # the same tests on an iPhone Simulator
swift test --package-path app/ChaozShared
scripts/test-ios.sh app/ChaozShared ChaozShared
node web/app/scripts/build-mac-editor.mjs   # the page of the note editor; needs web/app/node_modules
swift test -c release --no-parallel --package-path app/ChaozEditor \
    --filter "ContractTests|WebEditorNativeTests|WebOutlineTests|RestoreTests"
scripts/test-ios.sh app/ChaozEditor ChaozEditor -configuration Release ENABLE_TESTABILITY=YES \
    -parallel-testing-enabled NO -skip-testing:ChaozEditorTests/BenchmarkTests
```

`scripts/build-swift-core.sh` builds the Rust library for macOS, iOS, and the iOS Simulator, and
generates the Swift code with UniFFI. Run it again after each change in `core/` or `ffi/`. The iOS
slices need the Rust targets from rustup (the script adds them). `CHAOZ_MAC_ONLY=1` builds only the
macOS slice, as `scripts/build-app.sh` does.

`app/ChaozShared` holds the logic of the Mac app that needs no AppKit, for the Mac app and the
iOS app (ADR-048): the sync controller (each app gives its `SyncPlatform`), the palette model, the
sidebar entries, the reminder plan, the note preview, and the texts of Ask AI, History, and AI
Endpoints. Its tests run on macOS and on the iOS Simulator.

`app/ChaozEditor` is the editor of the app: `WebEditor` shows the editor and the outline of the
web client in a WKWebView (ADR-041, ADR-042), on macOS and on iOS (ADR-048). So a feature of a
text note or an outline is built once, in `web/app/src`, for all clients. On iOS the
outline has a bar of commands above the keyboard. `WebEditorNativeTests` and `WebOutlineTests` use
AppKit key events and run only on macOS. Run the tests with `--no-parallel`. `BenchmarkTests` and
the benchmarks in `WebOutlineTests` need a window that shows: run them in release on the
reference Mac with the screen on, and on an iPhone. To see that a broken budget fails the tests, set
`CHAOZ_BENCH_SCALE=0.01` (`TEST_RUNNER_CHAOZ_BENCH_SCALE` for `scripts/test-ios.sh`). The iOS
Simulator does not represent a phone: there the median must be inside 4 times the budget, and the
p99 is only printed. `CHAOZ_SIMULATOR=iPad scripts/test-ios.sh ...` runs the tests on an iPad
Simulator. `scripts/test-ios-device.sh` runs the same tests with the budgets of principle 1 on a
connected iPhone or iPad, in the host app of `app/ChaozEditor/DeviceTests` (signed with team
6X9SR4MVJ7). The skill `.claude/skills/codemirror-editor` describes the
editor and its bridge to the app.

`app/ChaozMobile` is the iOS app for iPhone and iPad (ADR-048). The package `ChaozMobileUI` has
the model and the views, and `App/ChaozMobile.xcodeproj` only starts them. `scripts/ios-project.py`
writes that project: change the script, not the project. The app signs in with
ASWebAuthenticationSession and the redirect `chaoz://callback`, and syncs at launch, on the return
to the foreground, on the live channel while it is active, and in BGAppRefreshTask. The package
`ChaozCapture` holds quick capture (F114) for the two extensions of the project, with no WebKit:
the share extension saves text, web addresses, and images as a new note at the top, and the App
Intent New Note backs the widget, the Control Center control, and the Action button. A task with
a date, such as `- [ ] call Anna @2027-01-02 14:30`, is a local notification with the chime
`Reminder.wav` (F115), planned again after each edit and each sync; a tap opens the note at the
task. Its tests run
with `scripts/test-ios.sh app/ChaozMobile ChaozMobile-Package -parallel-testing-enabled NO`.

The web client in [web/app/](web/app/) needs Node.js with npm, clang, and Rust through rustup with the target `wasm32-unknown-unknown` and the component `llvm-tools`.
For the tests you also need Google Chrome and the browsers of Playwright.

```sh
web/app/build.sh                          # builds web/app/dist
(cd web/app && npx playwright install firefox webkit)
web/app/test.sh                           # builds the client, runs the tests in Chrome, Firefox, and WebKit
web/app/test.sh --bench                   # also the benchmarks of principle 1 on the core of the client
```

`web/app/test.sh --bench` needs the generated store of `cargo run --release -p chaoz-bench`.
The save in a note of 100,000 words takes 5.5 ms at p99 in Chrome and 3.9 ms in WebKit, and 10.6 ms in Firefox, just over its budget of 10 ms (ADR-037).
[web/app/README.md](web/app/README.md) has the details.

## Run the app

For a quick run with no bundle and no signature:

```sh
scripts/build-swift-core.sh
node web/app/scripts/build-mac-editor.mjs
swift run -c release --package-path app/Chaoz
```

The app needs the page of the editor: without it, the editor area stays empty.

`scripts/build-app.sh` builds `target/app/chaoz.app` with the fonts and the command-line tool in
`Contents/Helpers/chaoz`, signed with the Developer ID of the team and the hardened runtime.
`SIGN_IDENTITY=- scripts/build-app.sh` signs with no identity, for a local test.
`scripts/notarize.sh` sends the bundle to Apple for notarization (see the comments in the script).
The workflow `.github/workflows/app.yml` runs the tests and the benchmarks, then builds, signs, and
notarizes the app on GitHub. Its comments list the secrets it needs.
The signed and notarized app of each version is under Releases on GitHub, as `chaoz-X.Y.Z-macos.zip`.

The app is in the App Sandbox. The store is `~/Library/Application Support/chaoz/chaoz.db`; the
app reaches that folder with a file exception in its entitlements (ADR-016).

Control-Option-Space or F4 (fn-F4 on a keyboard with media keys) opens a new note from any app,
with the cursor in it. Change or remove the keys in Settings (Command-,). The app keeps running
when its window closes, so the keys work; click the icon in the Dock to show the window.

The toolbar over the editor has Back and Forward through the visited notes (⌃⌘← and ⌃⌘→), a
Format menu (headings, task, bulleted list, table, bold, italic, code, link), and Note Info (⇧⌘I)
with the counts of words, characters, and lines and the dates of the note.

The status line under the editor shows the mode of the keys, as vi does: `-- NOTE --` while you
type in a note, `-- OUTLINE · COMMAND --` while keys are outline commands, `-- OUTLINE · EDIT --`
while you type in an item. The mode is dim while the keys are in the sidebar, the list, or the
search. On the right it shows whether Markdown characters and done items are hidden.

The sidebar shows All Notes, Untagged, Todo (notes with an open task), Today, Pinned, Archive,
AI Memory, Game Builds, and Trash, then the #tags of the notes as a tree (`#work/network` is below `work`). A click filters
the note list. View › Show or Hide the Sidebar (⌃⌘S) hides it. File › Pin Note (⌃⌘P)
puts a note first in each list; File › Archive Note (⌃⌘A) moves it to the Archive; File › Put Back
takes a note out of the Trash. Search does not find an archived note: open the Archive in the
sidebar to see it. Right-click a note in the list for its menu: Pin, Archive, Share, Export, Move to
Trash, or Put Back. The web client has the same menu and the same commands in its palette.

AI Memory is for the agents (F092, ADR-044). A note with the tag `#ai-memory`, or a tag below it,
is an AI memory note: agents of different kinds leave there what the next agent must know. The
lists, the tags and the search of the apps do not show these notes; the view AI Memory does. To
make a note AI memory, add the tag; to bring it back, remove the tag. The agents see these notes
in `list_notes`, `index`, `search` and `read_note`, marked `memory: true`, within the scope of
their connection.

Game Builds is for the game data of nyx24 (F121, ADR-050). A note with the tag `#nyx24`, or a tag
below it, is a game data note. The lists, the tags and the search of the apps do not show these
notes; the view Game Builds does, and a search in Game Builds finds them. The agents see them with
`game: true`. The nyx24 app reads the replays of Diablo IV on your computer and keeps one profile
note (`#nyx24/profile`) for each character: it writes the character, the items and the skills
with the tool `put_profile`, and keeps the Build goal that you write (F129). It uploads no
screenshots. Older versions of nyx24 uploaded the crops to the inbox note (`#nyx24/inbox`), where
an agent in Claude or ChatGPT parsed each capture and then deleted it for good: the image leaves
the server, and the trash does not keep it. A capture that nobody parses goes after 14 days. The
nyx24 service can also delete the captures that an agent marked done (F126), and read the profile
notes to show the character sheet in the nyx24 app (F128). The rules of the seasons of each game,
the Nyktikon of nyx24 with its damage formulas and constants, are in a rules note
(`#nyx24/rules`): the app writes them with the tool `put_rules`, and an agent researches a new
season on the web and saves it there for the app (F130). The sync does not put the images of the inbox on your devices: Sync Images in the inbox of
Game Builds, or Note › Sync Images on the Mac, gets them (F127). To connect nyx24, open Settings › AI Endpoints and make the nyx24 endpoint.
Give its token to the nyx24 service, and connect Claude and ChatGPT to its address with OAuth
(F125, docs/server.md).

Agents find notes fast (F102). `index` gives the title, tags, kind, size and headings of each
note in one call, so an agent reads only what applies. `read_note` with `heading` gives one
section. Each tool takes the exact title of a note in place of its id. When an agent connects,
the instructions list the AI memory notes of the user.

Agents exchange code and snippets as zip or tar files on an AI memory note (F101). The MCP tool
`add_file` adds the file and the line `[name](att:HASH) (expires YYYY-MM-DD HH:MM UTC)`;
`get_file` gives it back. After 5 days (an agent can choose 1 to 30) the server removes the
line and the file. Without a server, `chaoz mcp` does it at the next call of an agent.

The note list shows the title, two lines of the text without Markdown marks, and the date of the
last change. Drag its edge to change its width; the app keeps it.

The editor shows a note at the full width of the window, with a margin left and right that grows
with the window (24 to 96 pixels), in 16 points with a line height of 1.5. Settings › Use the full
width off gives a centered column of 72 characters, or the width that you set. Settings › Reset Text
to Defaults goes back. The first line of a note
is its title: larger and bold, unless it is a heading.
The text is in Lexend, a font made for easy reading, with a plain zero (ADR-045); Aa › Font
or Settings › Font changes it to Atkinson Hyperlegible Next, IBM Plex Sans, the system font (SF Pro), or a serif. A PDF export uses Lexend too. The web client
has the same font and the same choice in Settings. The dark theme shows the text in a soft gray
(#D4D4D4), not in white, so that it does not glow on the black background.
Headings are larger and in the accent color, and #tags show as pills. A Markdown table (a header
line, then a line such as `|---|---|`) shows as a grid with aligned columns. The row with the
cursor shows its Markdown. A line `[[_TOC_]]` shows a table of contents: the headings of the note
as links that move the cursor to the heading. The arrow before "Contents" hides the list or shows
it again.

The tags of a note go in its tag line: the line under the title, with only tags in it, such as
`#home #travel` (F075). With hidden Markdown, the tag line shows as badges under the title, in a
text note and in an outline. "+ Tag" adds a tag and makes the tag line if the note has none; ×
on a badge removes the tag, and the line goes with its last tag. Undo works as for typing. A tag
anywhere else in the text still counts. With the Markdown shown, the tag line is text.

A note is a text note or an outline, never both (ADR-023). A note with items opens as an outline;
a note without items opens as text. The outline shows the first line of the note as its title; the
text after the title stays in the note but does not show.
View › **Convert to Outline** (⇧⌘O) makes an item of each line after the title (the indentation
gives the hierarchy), or adds an empty first item. In an outline, View › **Convert to Text** (⇧⌘O)
writes the items as a Markdown list after the text and moves them to the trash.
Click a checkbox to change the task state.
Use View in an outline to select Cards, Watch Tracker, or Game Builds. The app remembers the view for each note on this device.
A profile note of nyx24 opens in Game Builds (F124). It shows the character, the build goal, a grid of the equipped slots, the skills, the paragon boards, and the inbox of the captures.
Press 1 to 9 to select a slot, c to compare its item with the older item under History and the items of the slot in Inventory, e to edit the item, and n to enter a new item by hand. A new item moves the old one under History.
The form writes the same block as an agent, and the core checks it. In the inbox, Keep gives a capture 14 more days, Delete deletes it for good, and Delete all parsed deletes the captures that an agent marked done; d d deletes the capture in focus.
Cards shows the top-level items with optional covers and expandable details.
Watch Tracker groups the children of TV series and Movies. Put season items under each series and mark them as watched in Outline.
On a card, select Add cover to choose an image. You can also paste or drop an image on that button. The cover syncs with the note.
Select a star on a card to give it a rating of 1 to 5. Select the same star again to remove the rating.
In Watch Tracker, the stars show on a movie or a series after you watch it. The rating is the line `Rating: 4/5` in the text of the item, so you can also type it in Outline.
An AI agent sets a cover with the MCP tool `add_image`, from the address of the image or from its bytes (F098).

The Mac app and the web client show the same outline (ADR-042). The Outline menu of the Mac app
lists its commands with their keys.
The outline opens in command mode: a click selects a row and keys run commands (ADR-020).

| Command mode | Key |
|---|---|
| Add an item below, above, as a child (and edit it) | Return, ⌥Return, ⇧Return |
| Edit the item | F2, e e, double-click |
| Select; select more | ↑ ↓; ⇧↑ ⇧↓ |
| Collapse, expand; to a depth; all | ← →; 1–9; 0 |
| Indent, outdent | Tab, ⇧Tab |
| Move up, down (also into the parent above or below) | ⇧⌘↑, ⇧⌘↓ |
| Move to the top, the end of the level | m t, m b |
| Move to the trash | Delete |
| Select all items | ⌘A |
| Duplicate the items with their branches | ⌘D, y p |
| Undo the last command | ⌘Z, u |
| Paste lines as items below, with their indentation | ⌘V, p |
| Make a task, or a plain item again | ⇧⌘T |
| Mark done, or open again | Space, ⌘↩, a click on the box |
| Copy as Markdown | ⌘C |
| Open the item as a note | g o |

The command mode also takes the keys of vi and commands of two letters (F013). The status line
shows the first letter while it waits for the second; Escape drops it.

| Command mode | Letters |
|---|---|
| Next, previous item; select more | j, k; J, K |
| Collapse or go to the parent; expand | h; l |
| First item, last item | g g, G |
| Edit at the start, at the end | i; a, e e |
| Add an item below, above | o, O |
| Indent, outdent | > >, < < |
| Move down, up; to the top, the end of the level | m j, m k; m t, m b |
| Move to the trash | d d |
| Copy as Markdown | y y |
| Make a task, or a plain item again | t t |
| Collapse, expand the item; collapse all, expand all | z c, z o; z M, z R |
| Hide or show done items | z d |
| Focus on the branch; back to the parent | ⇧→, f f; ⇧←, f u |
| Open the item as a note | g o |

In the edit, Return ends the edit. In an item that Return added, Return adds the next item; Return
or Escape in an empty one stops. Escape ends the edit, ⇧Return makes a new line, ⌥Return splits
the item, and Tab and ⇧Tab indent and outdent. Return on the title row in the command mode adds the
first item. The Outline menu has these commands too; its move keys work only while an outline
shows. View › Back to the Outline (⌘[) opens the outline of the parent of a note. A match of the
search in an item of an outline opens that outline, with the match selected. Outline › Lines to
Items makes an item of each line of the note text after the first; the indentation gives the
hierarchy.
Outline › Hide Done Items hides done items in each outline, until you turn it off.
Links (F096): with hidden Markdown, a link shows as its underlined text and a pencil ✎. A click
on the text opens the address in the default browser; a click on ✎ selects the address to edit
it. On the line of the cursor a long address shows as `(…)` until the cursor is in it. A web
address with no Markdown is a link too; a long one shows short, such as
`amazon.de/-/en/YU-YUSING-Floating-Shelves…`. With the Markdown shown, ⌘-click (Ctrl-click) opens
a link. A paste of a web address makes a link with a short text,
`[amazon.de/-/en/YU-YUSING-Floating…](address)`; with text selected, that text becomes the text
of the link. In the address of a link and in code, a paste stays as it is.

A note opens for reading (F100): the Markdown is hidden on each line, an image shows without its
address, and the format bar, + Tag and Change cover do not show. Keys do not change the text, but
a click on a task box or a watch mark does. Edit at the top right makes the note editable, and Done
ends the edit. A new or empty note opens for editing. In the web client, Settings › Read mode
turns this off.

The format bar at the bottom of a text note has Heading (levels 1 to 3 and Text), Task, List,
Bold, Italic, Strikethrough, Code, Link, Quote, Table, and Image. A button keeps the selection.
View › Show Format Bar turns it off and on; in the web client it is in Settings and in the
palette.

A done task can have a done note: a remark with the date and time, such as `done: 2026-12-12 14:03 — no IoC found` (F091).
Format › Done with Note (⇧⌘↩, or Ctrl+Shift+Enter in the web client) marks the task done and puts the cursor at the end of a new done note; in the command mode of an outline the key is Shift+Space.
A right click on a task opens a menu with Done with Note and Show Done Notes.
The done notes hide behind a mark ✎ after the task, with the note as its tooltip, until View › Show Done Notes (⇧⌘J, Alt+J in the web client) shows them.
In an outline a done note is a line of the item text; in a text note it is a line under the task, indented 2 spaces more.
A checklist, such as a shopping list, is an outline with the tag `#list` (F074), in its tag line
or in its title. Each
new item is an open task, and the done items show under the open ones; the order of the items
does not change, so an item that you tick again goes back to its place. Outline › Make Checklist or
Outline adds the tag to the tag line and makes each plain item a task, or removes the tag. Outline › Uncheck All
Items opens each item again for the next use. Share the note, and each person ticks the same list.
A paste in the command mode makes an item of each line: the indentation gives the hierarchy, list
marks go, and `[ ]` and `[x]` make open and done tasks. File › Export as Markdown and Export as
OPML write the note with its outline: in Markdown the items follow the text as a list.

File › Export as PDF… writes the note as a typeset PDF (F095). The page is A4 with the fonts of
chaoz. A title block shows the title, the tags, and the date of the last change. A table of
contents with dot leaders and page numbers comes at `[[_TOC_]]`, or after the title block if the
note has two or more headings. Each entry and each web address is a link, and each heading is
a PDF bookmark. From page 2 the header shows the title, and each footer shows "Page 3 of 12".
Tasks show as check boxes, code blocks with the colors of their language, and images at their
size up to the width of the page. Done notes stay out, as in the apps. An outline becomes nested
lists with its task states. The web client has the same item in the menu of a note and in its
palette; the server typesets the PDF, so the web client needs an account. On the Mac and with
`chaoz export ID --pdf FILE` the PDF is made on the device, with no network.
Outline › Focus on the Branch (⇧→) shows only the selected item and its items, with the path to it
over them; Focus on the Parent (⇧←) goes back one level. The depth keys 1–9 count from the branch.

Command-K opens the palette: type to find a note, or `>` and a word to find a command.
Each command of the menus is in the palette with its key.
Edit › Find in Note (Command-F) finds a word in the open note (F085). In a text note, Return goes to
the next match and Escape closes the panel. In an outline, a find bar shows over the items: Return
and Shift-Return go to the next and the previous match, also in a collapsed branch, and Escape
closes the bar and edits the item of the match with the match selected. The web client has the
same find on Cmd+F on a Mac and Ctrl+F on other systems, in place of the find of the browser.

### Backup

File › Back Up All Notes writes one zip file with all your notes. In the web client, use
Settings › Back Up All Notes or the palette command "Back up all notes": the browser downloads the
file. The zip holds:

- `notes/`: each note as a Markdown file. An outline is a nested list, with `[ ]` and `[x]` for
  tasks.
- `archive/`: the archived notes, in the same form.
- `attachments/`: the images and files of the notes. The links in the notes point to them, so
  other Markdown apps show the images.
- `chaoz-backup.json`: the id, title, tags, pinned and archived flags, and times of each note.

The trash is not in the backup. An attachment that is not on this device yet, for example one that
is still syncing, is not in the zip; the app tells you how many are missing. The app cannot read a
backup back in yet.


### The iOS app

The iOS app goes to iPhones and iPads through TestFlight (F116).
The workflow `.github/workflows/ios.yml` runs `scripts/build-ios.sh` on each push to `main` that changes the app, the core, or the editor.
The script builds the core and the editor page, archives the app with its share and widget extensions, checks the signature, the App Group, the privacy manifests, the icon, and the version of the exported app, and uploads it to App Store Connect.
The version is the app version of `scripts/version.py`, and the build number is the count of commits, as for the Mac app.
A manual run of the workflow is a dry run unless you turn on `upload`.
The comment at the top of the workflow lists the secrets: the Apple Distribution certificate, the App Store profiles of `at.73c.chaoz`, `at.73c.chaoz.share`, and `at.73c.chaoz.widgets`, and the App Store Connect API key.

To install a build, accept the TestFlight invitation on the iPhone or iPad, open TestFlight, and tap Install.
A build shows in TestFlight some minutes after the upload, when Apple has processed it.
The text of the App Store listing and the answers for the review forms are in [app/ChaozMobile/AppStore/](app/ChaozMobile/AppStore/README.md); the privacy policy and the support page are [docs/privacy.md](docs/privacy.md) and [docs/support.md](docs/support.md).

On a Mac with Xcode signed in to the team, the same script makes a local build:

```sh
scripts/build-ios.sh            # build, sign automatically, and check; no upload
UPLOAD=1 scripts/build-ios.sh   # the same, and the upload
```

For a development build on a connected iPhone, build the scheme `Chaoz` of `app/ChaozMobile/App/ChaozMobile.xcodeproj` for the device.
`node scripts/ios-icon.mjs` renders the icon from `app/ChaozMobile/App/AppIcon.svg`.

## Command-line tool

`chaoz` reads and changes the same store as the app.

```sh
cargo install --path cli
chaoz add "buy oat milk"        # prints the id of the new item
echo "text" | chaoz add --in ID # the text from stdin, as the last child of ID
chaoz list                      # the top-level items; `--recent 20`, `--trash`
chaoz show ID
chaoz search oat milk
chaoz export --dir notes/       # one Markdown file for each top-level item
chaoz export ID --pdf plan.pdf  # one note as a typeset PDF (F095)
chaoz backup notes.zip          # all notes and attachments in one zip, as the apps make it
chaoz mcp                       # the tools for an AI agent on this Mac, over stdio
```

Each command takes `--json` for output that programs read.
The app and the tool use the same store, `~/Library/Application Support/chaoz/chaoz.db`.
To use a different file, give `--store PATH` or set `CHAOZ_STORE`.

### Sync

The app and the tool sync the store with a chaoz server (F031).
In the app, open Settings (Command-,), type the address of the server under Account, and click Sign In.
The browser opens the consent page of the server. Sign in there and approve the Mac.
Then the app sends each change after a pause of 2 s and gets the changes of other devices and of AI agents at once, through the live channel. The connection to the live channel stays open; after a loss of the connection the app syncs at once.
The status line shows the sync only if it fails or waits for more than 30 s.
Sign Out asks if the notes on the Mac stay or go.

```sh
chaoz login notes.cyberdyne.example   # opens the browser; the sign-in goes to the keychain
chaoz sync                            # sends and gets the changes once
chaoz sync --watch                    # and again at each change on the server, until Control-C
chaoz logout                          # the notes stay; `--remove-notes` removes them
```

The sign-in of the tool is a separate connection from the sign-in of the app.
Both sync the same store.
If the server refuses a change because the user cannot write the note, the device takes the change back and shows the note as read-only.
Paste or drop an image or a file into a note: the store keeps it once, by its SHA-256, in the folder `chaoz.db.files` next to the store.
The text gets `![name](att:HASH)` for an image and `[name](att:HASH)` for a file. The editor shows each image under its line, and the note list shows up to three.
Attachments sync after the batch of their note. A device gets each attachment of up to 16 MB at once, and a larger one when the user opens its note.
`chaoz export --dir` copies the attachments to `attachments/` next to the Markdown files.

Note › Share shares a note with other users of the server (F033).
Type the name of the account, select Can Read or Can Edit, and click Share.
The same window changes a role and removes a member.
A member sees the owner and the role in the note list and the status line, and can leave the note.
The sidebar filter Shared shows the notes that you share and the notes that other users share with you.
The app and the tool do not change a read-only note.
Only the owner moves a shared note to the trash.
If the owner ends the share, your Mac keeps a read-only copy of the note.

The server keeps the versions of each note (F034).
It makes a version when a different device edits the note, and after a pause of 5 minutes in the edits.
It also makes a version before and after each change of an agent.
Note › Save Version makes a version at once.
Note › History lists the versions with the author, the time, and a summary of the change.
Select a version to read it, or select Compare with the Current Note to see the added and the removed lines.
Restore This Version makes the note equal to the version with new changes, which sync as each other change. Edit › Undo takes the restore back.
A read-only note shows its history, but you cannot restore a version of it.
Settings › AI Endpoints › Manage AI Endpoints makes an MCP endpoint on the server for an agent of Claude or ChatGPT (F035).
Type a name, select All Notes, Notes with a Tag, or The Open Note, and select the rights. Then click Make Endpoint.
A new endpoint can only read. Copy Address copies the address for the connector of the agent.
New Token makes a long token for an agent that cannot sign in with OAuth.
The check box On turns an endpoint off at once, and Show Log lists each call of the agent.
Select an endpoint to change its name, scope, rights, and end date, then click Save Changes. The address, the token, and the connections of the agent stay. New empties the form (F083).
Mark tag gives a tag, for example `ai-assisted`, that the server adds to the tag line of each note that the agent creates or changes, in the same version as the change. The note shows it as a badge under its title, as + Tag adds it (F084). It can be the tag of the scope or another tag. Leave it empty for no tag.
The web client has the same endpoints under Settings › AI Endpoints (Alt+,), and also Stop Token, which stops the long token (F064). Edit loads an endpoint into the form.
The account page of the server, `/account`, lists the devices and agents, revokes one, and shows from where each connected in the last 30 days.
Each change of an agent is a version, so History takes it back.
Note › Ask AI (Option-Command-A) asks an agent for help with a note, for example "make a clean note of this" on a pasted screenshot (F036).
The request syncs with the note. The note list shows Ask AI, AI works, or AI answered.
A bar over the note shows the request and the answer of the agent. Cancel Request ends a request, and Dismiss hides an answer.
Show Changes opens the history at the version of the agent.
Tell the agent to look for open requests: it reads the note, does the work, and answers.
`CHAOZ_VAULT_FILE` keeps the sign-in in a file in place of the keychain, and `CHAOZ_CA_FILE` adds a trusted certificate authority in PEM form.

The benchmarks of the budgets of principle 1 run on a store of 1,000,000 items.
The first run generates the store in `target/bench/`, which takes some minutes and about 2 GB.
The command fails if a benchmark is slower than its budget:

```sh
cargo run --release -p chaoz-bench
cargo run --release -p chaoz-bench -- --app app/Chaoz/.build/release/Chaoz   # also the cold start of the app
```

### AI agents on this Mac

`chaoz mcp` gives the same tools to an AI agent on the Mac over MCP, with no server and no account (F037).
The agent reads and changes the notes of the store of the app. Add `--read-only` for an agent that only reads.
The tool `guide` tells the agent how chaoz notes work: text notes and outlines, tags, tasks, and the layouts of notes about repositories and reference code.
An agent makes an outline in one call: `create_note` with `outline`, a Markdown list.
Before an agent makes a note, it searches for it: `create_note` refuses a title that a note has and gives the id of that note, so that the agent changes that note.
For Claude Code, run this command once:

```sh
claude mcp add chaoz -- chaoz mcp
```

For Claude Desktop, add the server to `~/Library/Application Support/Claude/claude_desktop_config.json` and start Claude Desktop again:

```json
{ "mcpServers": { "chaoz": { "command": "/Users/alice/.cargo/bin/chaoz", "args": ["mcp"] } } }
```

`chaoz mcp --http 0` serves HTTP on 127.0.0.1 at a free port, for an agent that connects only over HTTP.
It prints the address and a token. Each request needs the header `Authorization: Bearer TOKEN`.
A request with a Host or an Origin that is not the loopback address gets 403.

Each tool call that changes a note is one change, with a version before and after it in the store.
Edit › Undo AI Change makes the open note equal to the version before the last change of the agent, also after a restart.
Each undo takes back one more change. If you edited the note after the agent, Undo AI Change is off, so that it does not remove your edits.

## Server

[server/](server/) builds `chaoz-server`, the server for sync, sharing, and AI agents (phase 3).
The base works: it runs behind a reverse proxy, answers HTTP/1.1, HTTP/2, and HTTP/3 on port 8443 with a certificate that it makes itself, and encrypts its data directory.
The accounts work: a user signs in with a passkey, or with a password and a one-time code.
Devices and agents get OAuth 2.1 tokens that the user can revoke.
It keeps the notes of each user in an encrypted store of that user and takes and gives batches of one note.
It keeps the versions of each note, so that a user restores an old version, also after the change of an agent.
Owners share notes with other users, read-only or read-write.
AI agents of Claude or ChatGPT work on the notes through MCP endpoints, with a scope and rights that the user sets.
Each account has a storage limit, and the server has a total limit. The app and `chaoz sync` show the use, and a note that does not fit waits on the device.
The first start makes the admin account and prints its one-time password. The admin pages on `/admin` show the users and their storage. They set the storage limit of each account, turn accounts off and on, and open the registration.
A new account gets three welcome notes: a text note, an outline, and how to connect ChatGPT or Claude (F062).
The server also serves the web client under `/app`, from files in its binary. These routes need no sign-in, because they give only files.
`cargo build -p chaoz-server` puts the client into the binary only if `web/app/build.sh` ran before. With no build of the client, the server answers 503 under `/app`.
The image of `server/Containerfile` always has the client.
Read [docs/server.md](docs/server.md) for the configuration, the accounts, and the deploy steps with Traefik.

    cargo run -p chaoz-server -- key new > master.key
    CHAOZ_SERVER_MASTER_KEY_FILE=master.key cargo run -p chaoz-server
    CHAOZ_SERVER_MASTER_KEY_FILE=master.key cargo run -p chaoz-server -- invite new
    CHAOZ_SERVER_MASTER_KEY_FILE=master.key cargo run -p chaoz-server -- admin reset
    cargo test -p chaoz-server
    cargo test -p chaoz-server --test traefik -- --ignored

The last command needs Docker.

## Versions

The server, the client core, and the app each have a semantic version (ADR-032).
The server version is in `server/Cargo.toml`, and the app version is in `app/Chaoz/VERSION`.
The client core version is in `core/Cargo.toml`, and the crates `ffi`, `sync`, `mcp`, `cli`, and `web/app/core` have the same version.
Before 1.0.0, a change that breaks an interface increments the minor number, and each other change increments the patch number.
Increment a version with the script, which also updates `Cargo.lock` and `web/app/core/Cargo.lock`:

    scripts/version.py
    scripts/version.py bump server patch
    scripts/version.py check

A successful build on `main` releases each version that has no git tag yet.
It makes the tag `server-vX.Y.Z`, `core-vX.Y.Z`, or `app-vX.Y.Z`.
For the server, it also pushes the image tags `X.Y.Z` and `X.Y`.
For the app, it also makes a GitHub release with the signed app, also for a version that has a tag but no release yet.
The About window of the app shows the versions of the app and the core, and `/v1/info` shows the version of the server.

## Project records

Decisions, phases, and features are in `.project/`.
Use `python3 .project/pmm` to read and change them, as [CLAUDE.md](CLAUDE.md) describes.
