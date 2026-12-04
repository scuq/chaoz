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
```

`scripts/build-swift-core.sh` builds the Rust library and generates the Swift code with UniFFI.
Run it again after each change in `core/` or `ffi/`.

The test of the budgets on a store of 1,000,000 items is slow.
Run it in release mode:

```sh
cargo test --release -p chaoz-core --test perf -- --ignored --nocapture
```

## Project records

Decisions, phases, and features are in `.project/`.
Use `python3 .project/pmm` to read and change them, as [CLAUDE.md](CLAUDE.md) describes.
