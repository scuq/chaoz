# chaoz

<img src="docs/brand/wordmark-outlined.svg" alt="chaoz: bring order to chaoz." width="480">

chaoz is one fast store for the notes, outlines, tickets, and drawings of one person who is not organized.
The first scope is a notepad and an outliner for macOS, on a core in Rust.
Read [docs/principles.md](docs/principles.md) for the plan and the principles, and [docs/research.md](docs/research.md) for the model tools.

## Status

Phase 1 (notepad) is in progress.
The core is in [core/](core/): the store, the merge of changes from many devices, and the search.
The interface for the apps is in [ffi/](ffi/), and the Swift package that wraps it is in [app/ChaozCore/](app/ChaozCore/).
The macOS app and the command-line tool are not built yet.

## Build and test

You need Rust 1.90 or later. For the Swift package, you need Xcode 27 on a Mac with Apple silicon.

```sh
cargo test --workspace
scripts/build-swift-core.sh
swift test --package-path app/ChaozCore
swift test -c release --package-path app/ChaozEditor
```

`scripts/build-swift-core.sh` builds the Rust library and generates the Swift code with UniFFI.
Run it again after each change in `core/` or `ffi/`.

`app/ChaozEditor` is the Markdown editor (ADR-006). Its tests include the editor benchmarks of
principle 1, so run them in release on the reference Mac. To see that a broken budget fails the
tests, set `CHAOZ_BENCH_SCALE=0.01`.

## Run the app

For a quick run with no bundle and no signature:

```sh
scripts/build-swift-core.sh
swift run -c release --package-path app/Chaoz
```

`scripts/build-app.sh` builds `target/app/chaoz.app` with the fonts and the command-line tool in
`Contents/Helpers/chaoz`, signed with the Developer ID of the team and the hardened runtime.
`SIGN_IDENTITY=- scripts/build-app.sh` signs with no identity, for a local test.
`scripts/notarize.sh` sends the bundle to Apple for notarization (see the comments in the script).
The workflow `.github/workflows/app.yml` runs the tests and the benchmarks, then builds, signs, and
notarizes the app on GitHub. Its comments list the secrets it needs.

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
and Trash, then the #tags of the notes as a tree (`#work/network` is below `work`). A click filters
the note list. View › Show or Hide the Sidebar (⌃⌘S) hides it. File › Pin Note (⌃⌘P)
puts a note first in each list; File › Archive Note (⌃⌘A) moves it to the Archive; File › Put Back
takes a note out of the Trash.

The note list shows the title, two lines of the text without Markdown marks, and the date of the
last change. Drag its edge to change its width; the app keeps it.

The editor shows a note as a centered column of 80 characters (change the width in Settings).
Headings are larger and in the accent color, and #tags show as pills. A Markdown table (a header
line, then a line such as `|---|---|`) shows as a grid with aligned columns. The row with the
cursor shows its Markdown.

Notes with outline items show the prose and outline in one scroll view.
Click a checkbox to change the task state.
Right-click an item for its commands.
Outline › **Add Group** adds a top-level item that can hold child items.
Format › **Insert Outline** (⌥⌘O) puts a named outline after the line of the cursor, so text can
come before, between and after outlines. Type its name, then press Return to add its first item.
In a note with items and no outline marker yet, the items move into the new outline.
The note text keeps the place as a line `<!-- outline:ID -->`, which other Markdown apps do not
show (ADR-022). Edits of the text around an outline cannot remove it.
View › **Focus Outline** (⇧⌘O) opens the keyboard view in command mode.
In command mode, a click selects a row and keys run commands (ADR-020).
Press ⇧⌘O again to return to the note.

| Command mode | Key |
|---|---|
| Add an item below, above, as a child (and edit it) | Return, ⌥Return, ⇧Return |
| Edit the item | F2, e e, double-click |
| Select; select more | ↑ ↓; ⇧↑ ⇧↓ |
| Collapse, expand; to a depth; all | ← →; 1–9; 0 |
| Indent, outdent | Tab, ⇧Tab |
| Move up, down (also into the parent above or below) | ⇧⌘↑, ⇧⌘↓ |
| Move to the top, the end of the level | ⌥⇧⌘↑, ⌥⇧⌘↓ |
| Move to the trash | Delete |
| Select all items | ⌘A |
| Duplicate the items with their branches | ⌘D, y p |
| Undo the last command | ⌘Z, u |
| Paste lines as items below, with their indentation | ⌘V, p |
| Make a task, or a plain item again | ⇧⌘T |
| Mark done, or open again | Space, ⌘↩, a click on the box |
| Copy as Markdown | ⌘C |
| Open the item as a note | ⌘O |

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
A paste in the command mode makes an item of each line: the indentation gives the hierarchy, list
marks go, and `[ ]` and `[x]` make open and done tasks. File › Export as Markdown and Export as
OPML write the note with its outline: in Markdown each outline stands at its place as a list.
Outline › Focus on the Branch (⇧→) shows only the selected item and its items, with the path to it
over them; Focus on the Parent (⇧←) goes back one level. The depth keys 1–9 count from the branch.

Command-K opens the palette: type to find a note, or `>` and a word to find a command.
Each command of the menus is in the palette with its key.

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
```

Each command takes `--json` for output that programs read.
The app and the tool use the same store, `~/Library/Application Support/chaoz/chaoz.db`.
To use a different file, give `--store PATH` or set `CHAOZ_STORE`.

The benchmarks of the budgets of principle 1 run on a store of 1,000,000 items.
The first run generates the store in `target/bench/`, which takes some minutes and about 2 GB.
The command fails if a benchmark is slower than its budget:

```sh
cargo run --release -p chaoz-bench
cargo run --release -p chaoz-bench -- --app app/Chaoz/.build/release/Chaoz   # also the cold start of the app
```

## Project records

Decisions, phases, and features are in `.project/`.
Use `python3 .project/pmm` to read and change them, as [CLAUDE.md](CLAUDE.md) describes.
