# chaoz

chaoz is one fast store for the notes, outlines, tickets, and drawings of one person who is not organized.
The first scope is a notepad and an outliner for macOS, on a core in Rust.
Read [docs/principles.md](docs/principles.md) for the plan and the principles, and [docs/research.md](docs/research.md) for the model tools.

## Status

Phase 1 (notepad) is in progress.
The core store is in [core/](core/).
The app, the command-line tool, and the search are not built yet.

## Build and test

You need Rust 1.90 or later.

```sh
cargo test --workspace
```

The test of the budgets on a store of 1,000,000 items is slow.
Run it in release mode:

```sh
cargo test --release -p chaoz-core --test perf -- --ignored --nocapture
```

## Project records

Decisions, phases, and features are in `.project/`.
Use `python3 .project/pmm` to read and change them, as [CLAUDE.md](CLAUDE.md) describes.
