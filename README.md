# chaoz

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

The first build of the app has no bundle and no signature yet (F009):

```sh
scripts/build-swift-core.sh
swift run -c release --package-path app/Chaoz
```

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
The store is `~/Library/Group Containers/group.6X9SR4MVJ7.at.73c.chaoz/chaoz.db`.
macOS lets only a signed build with the App Group use that folder, so a build with no
signature uses `~/Library/Application Support/chaoz/chaoz.db`.
To use a different file, give `--store PATH` or set `CHAOZ_STORE`.

The benchmarks of the budgets of principle 1 run on a store of 1,000,000 items.
The first run generates the store in `target/bench/`, which takes some minutes and about 2 GB.
The command fails if a benchmark is slower than its budget:

```sh
cargo run --release -p chaoz-bench
```

## Project records

Decisions, phases, and features are in `.project/`.
Use `python3 .project/pmm` to read and change them, as [CLAUDE.md](CLAUDE.md) describes.
