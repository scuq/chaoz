---
id: F095
title: Export as PDF: a note as a typeset PDF with a table of contents, bookmarks, links and page numbers
status: done
phase: P03
tags: [pdf, app, web, cli, server]
decisions: []
files: [pdf/, cli/src/main.rs, cli/Cargo.toml, cli/tests/pdf.rs, ffi/src/lib.rs, ffi/Cargo.toml, server/src/pdf.rs, server/src/app.rs, server/src/lib.rs, server/Cargo.toml, server/Containerfile, server/tests/sync.rs, .github/workflows/server.yml, scripts/version.py, Cargo.toml, web/app/src/App.svelte, web/app/src/worker.js, web/app/src/lib/sync.js, web/app/test/e2e.mjs, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Sources/ChaozApp/NoteList.swift, app/Chaoz/Tests/ChaozAppTests/NoteListTests.swift, README.md, docs/server.md]
---

## Goal
A note exports as a PDF that looks typeset, not like a Markdown print: A4 with the fonts of chaoz, a title block, a clickable table of contents with page numbers, PDF bookmarks, page numbers, a header, links. In the Mac app, the web client and the command-line tool.

## Requirements
- The crate pdf: Markdown (pulldown-cmark) to Typst content, each text as a Typst string, so no character of a note is markup; Typst 0.15 lays out and writes the PDF with the fonts of the app embedded; no files, no network.
- Look: A4, Atkinson Hyperlegible Next, IBM Plex Mono for code, red headings, title block with tags and date, TOC at [[_TOC_]] or after the title block with 2+ headings, Page N of M, title in the header from page 2, check boxes, tables, code colors, quotes, images up to the page width, web addresses as links, done notes left out.
- Mac: File › Export as PDF… and the note list menu, through ffi export_pdf. Web: note menu and palette, through GET /v1/sync/notes/ID/pdf (needs an account). CLI: chaoz export ID --pdf FILE.

## Acceptance
chaoz-pdf typesets a text note and an outline (pdf/tests/render.rs): PDFKit shows 4 pages, a bookmark for each heading, TOC links to the right pages, web links, Page N of M, the title in the header from page 2; text with # $ * < @ [ stays text; done notes stay out; a missing image shows as [image: name]. chaoz export ID --pdf writes it (cli/tests/pdf.rs). GET /v1/sync/notes/ID/pdf gives it to a reader, 404 to another user, 401 with no token (server/tests/sync.rs). The Mac app and the web client have Export as PDF in the note menus.
