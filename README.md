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

Window › Outliner Spike opens the outliner spike of F011 on its own store of 10,000 items
(`outline-spike.db` next to the store; the first open makes the items). Escape selects the item
and starts the navigation mode; Return types again. The window subtitle shows the time of the last
command.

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
