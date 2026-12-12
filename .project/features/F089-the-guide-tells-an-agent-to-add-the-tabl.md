---
id: F089
title: The guide tells an agent to add the table of contents and to keep headings short
status: done
phase: P03
tags: [mcp]
decisions: []
files: [mcp/src/guide.md, mcp/src/lib.rs]
---

## Goal
Notes of agents have a table of contents with [[_TOC_]] and short headings. Before, an agent wrote a full sentence as a heading.

## Requirements

## Acceptance
mcp/src/guide.md tells the agent to put [[_TOC_]] after the title and tag lines of each text note with headings, and to keep each heading to a few words (about 60 characters) with the sentence as text below it. The instructions of initialize say the same. cargo test -p chaoz-mcp passes.
