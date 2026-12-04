---
id: ADR-001
title: SQLite with FTS5 is the store and search engine
status: accepted
date: 2026-12-04
tags: [store, search, core]
superseded_by:
files: [docs/principles.md]
---

## Context
The core needs one engine for the store and one for the search (open question in docs/principles.md).
The engine must run on each platform that chaoz can get: macOS, iOS, Android, Windows, and Linux.
The owner set the size target to 1,000,000 items, because the number of items can grow quickly.
A list in chaoz is a query on the store (principle 3), so the engine must answer queries, not only read keys.
A test on 2026-12-04 loaded 1,000,000 synthetic items (46 million words, 344 MB of text) into SQLite 3.54 with FTS5 on an Apple silicon Mac.
Open by id took 0.01 ms, a save of a short item with its index took 0.05 ms, and a save of a 151 kB item took 8.6 ms.
A search for a rare word, a medium word, a prefix of three letters, or two terms took 0.5 ms to 8 ms.
A search for a word in more than 200,000 items took 240 ms to 400 ms with the order by relevance, and 0.06 ms with the order newest first.
The file was 859 MB with a word index and 1,542 MB with a trigram index.
The test used a warm cache and one index row for each item.
The alternatives were files with an index, a key-value store (redb, LMDB, RocksDB), DuckDB, and Tantivy for the search.

## Decision
The store is one SQLite database file in WAL mode on each device.
The search is the FTS5 extension of SQLite in the same file, with a word tokenizer and prefix indexes.
The size target for each budget of principle 1 is a store of 1,000,000 items.
The core puts the search behind one interface, so that a different search engine can replace FTS5 and the store stays.
The default order of search results is newest first.
The order by relevance applies only when the number of matches is small enough for the search budget.
Files are not the store. A folder of Markdown files can be a one-way mirror of the store later.

## Consequences
Each platform uses the same store code, and SQLCipher stays possible for an encrypted local store.
A change to many items, such as a move of a subtree or an undo, is one transaction.
The benchmarks of principle 1 use a store of 1,000,000 items.
A broad search shows the newest matches first, not the best matches.
If the owner needs the order by relevance or tolerance for typing errors on broad searches, Tantivy replaces FTS5 behind the search interface.
The index is about 2.5 times the size of the text, which is important on a phone.
Do the test again with one index row for each block of text before the item format is fixed, because that index has more rows than items.
Do not use the trigram tokenizer for the main index, because it doubles the file size.
