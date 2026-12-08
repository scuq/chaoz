---
id: F075
title: A tag line: the line under the title with only tags shows as badges, with + Tag and a remove button
status: done
phase: P01
tags: []
decisions: []
files: [web/app/src/lib/tagline.js, web/app/src/lib/editor.js, web/app/src/editor.css, web/app/src/lib/outline.js, web/app/src/OutlineView.svelte, web/app/test/tagline.test.mjs, web/app/test/outline.test.mjs, web/app/test/e2e.mjs, web/app/test.sh, mcp/src/guide.md, README.md]
---

## Goal
Each note has a place for its tags: the tag line, the second line of the text when it holds only #tags. With hidden Markdown it shows as badges under the title, in a text note and in an outline, with + Tag to add a tag and × to remove one. The tags stay text, so sync, sharing, search, the views, and the AI tools need no change. The tag #list of a checklist (F074) goes into this line.

## Requirements

## Acceptance
With hidden Markdown, the second line of a note with only tags shows as badges under the title, in a text note and in the title row of an outline; + Tag adds a cleaned tag to the line or makes the line; × removes a tag, and the line with its last tag; undo restores it; with the Markdown shown the line is text; a read-only note shows the badges without buttons. Make Checklist puts #list into the tag line. tagline.test.mjs, outline.test.mjs and the e2e steps pass in Chrome, Firefox and WebKit, and the Swift tests pass.
