# Research: Org mode, Bear, and Checkvist

## BLUF

This document records what makes three model tools good in their field, and what chaoz takes from each.
The research covers Org mode, Bear, and Checkvist.
The speed targets for chaoz are proposals.
The last section maps each concept to a verdict: taken, changed, or left out.
Read that table before you file a feature.

## Method

Each tool has the same four parts: what it does best, how it does it, where it is weak, and its sources.
The facts come from the documentation of each vendor first, then from user reports.
A user report shows one opinion, and the text gives its year when the year is known.
A claim that no source confirmed has the mark "unconfirmed".
The Bear opening time is a vendor measurement.
The Checkvist slowdown is a user report, and the list size is the developer's own practice.
These observations do not establish a common benchmark.
All sources were read on 2026-12-04.

## Org mode

Org mode is the outline, task, and note system of Emacs.
It started in 2003, and its tagline is "Your life in plain text."

### What Org mode does best

Users name these concepts as the reason they stay:

- The outline is the data structure. Each item is a heading in a tree, and the tree folds, nests, and moves.
- A heading becomes a task with one key. The states are a list that the user defines, for example `TODO FEEDBACK VERIFY | DONE DELEGATED`.
- Tags and properties inherit. A subheading gets the tags of its parent, so the user classifies one time at the top.
- Dates bring items back. A scheduled item moves forward each day until it is done, and a deadline warns in advance.
- Repeaters cover three cases: a fixed interval, the next future date, and an interval from the completion date.
- The agenda is a query. Items stay where the user wrote them, and the agenda selects them from many files.
- Capture and refile are two steps. The user writes now and moves the entry later.
- The store is plain text.
- Clocking records work time in the entry, and the totals add up through the tree.
- Babel runs code blocks in the document and passes data between languages.

### How Org mode does it

The file is the database, and each view is a query.
State, tags, dates, properties, and clock lines are in the heading, and the agenda stores nothing.
One syntax holds notes and tasks, because a stated goal was project planning directly in a notes file.
Org mode started from frustration with the outline commands of Emacs, so visibility cycling and structure commands came first.
The syntax has a small fixed core: headings, sections, property drawers, and planning lines.
The syntax specification lists nine greater elements, 12 lesser elements, and 17 object types.

### Where Org mode is weak

These weak points matter for chaoz:

- Emacs is the only full client. Each other parser supports a subset.
- The commands are hard to learn. One review calls them "memory-taxing, and finger-twisting".
- The agenda sees only the files in `org-agenda-files`. Capture templates and refile targets are variables that the user must configure.
- The text search of the agenda covers only the agenda files and one more list of files.
- Org mode has no first-party mobile app and no sync. Users report sync tools that damaged their notes.
- The agenda is slow with more than about 1,000 agenda files.
- One incorrect character can stop the parser for a subtree, a user reports.
- The agenda punishes a user who falls behind. A user calls it "an ever growing wall of shame".

Users who left name mobile use as the largest reason.
They also name the time for configuration, and that the tool forced a structure on them.

### Sources for Org mode

- https://orgmode.org/manual/Summary.html
- https://orgmode.org/manual/History-and-Acknowledgments.html
- https://orgmode.org/manual/Workflow-states.html
- https://orgmode.org/manual/Tag-Inheritance.html
- https://orgmode.org/manual/Deadlines-and-Scheduling.html
- https://orgmode.org/manual/Repeated-tasks.html
- https://orgmode.org/manual/Agenda-Views.html
- https://orgmode.org/manual/Agenda-Files.html
- https://orgmode.org/manual/Search-view.html
- https://orgmode.org/manual/Capture.html
- https://orgmode.org/manual/Refile-and-Copy.html
- https://orgmode.org/manual/Clocking-commands.html
- https://orgmode.org/manual/Org-Mobile.html
- https://orgmode.org/worg/org-contrib/babel/intro.html
- https://orgmode.org/worg/org-syntax.html
- https://orgmode.org/worg/agenda-optimization.html
- https://lwn.net/Articles/957316
- https://news.ycombinator.com/item?id=22767658
- https://news.ycombinator.com/item?id=42076200
- https://forum.obsidian.md/t/why-did-you-choose-obsidian-instead-of-emacs/17030/8

## Bear

Bear is a Markdown notes app for Apple platforms.
The first release was in 2016, and Bear 2 followed on 2023-07-11 with a new editor.
Bear is the bar for the appearance of chaoz.

### What Bear does best

These properties make the bar concrete:

- Bear has its own font, Bear Sans, with a large x-height and true italics. The stated goal is a font that supports the prose silently.
- The user controls font, size, line height, line width, and paragraph spacing.
- Bear has three free themes and more than 35 paid themes.
- The editor styles Markdown while the user types, and it can hide the Markdown characters.
- The layout has three panes: tags, note list, and editor.
- Tags replace folders. The user types `#tag` in the text, `#a/b` nests, and a note can have many tags.
- Search has operators that combine, for example `@todo`, `@untagged`, `@lastXdays`, `-word`, and `"phrase"`.
- The characters `[[` complete a note title, and the app shows backlinks.
- The share extension creates a note, or adds text to a note, from each app.
- The export has open formats: plain text, Markdown, and TextBundle.

### How Bear does it

Bear 2 has a custom text engine, written again from zero.
Bear 2 opens large notes more than five times faster, and a 94,000-word novel opens in 55 ms, the vendor says.
The store is one SQLite file on the device, and CloudKit moves the data between devices.
Bear has no server of its own, and the user needs no account.
Bear does not encrypt the local database, so that widgets and extensions can read it.
The sync is end-to-end encrypted only when the user turns on iCloud Advanced Data Protection.
Also in that case, note titles and tag names stay unencrypted.
Bear encrypts one note at a time with AES-GCM-256 and one key per note, as a paid function.
The app is native: C++, Objective-C, and Swift, a secondary source says.

### Where Bear is weak

These weak points matter for chaoz:

- The native apps run only on Apple platforms. The web client is paid, and it does not work with Advanced Data Protection.
- Sync is paid and works only through iCloud.
- A lost note password loses the note. Encrypted notes are absent from search tools, widgets, and the command-line tool.
- Tasks are checkboxes only. No source showed due dates, task views, or an outliner (unconfirmed).
- The command-line tool `bearcli` runs only on macOS.
- The notes are rows in a private schema. The way out is the export.
- Users miss saved searches, a sort order per list, and a separation of work and private notes.
- The global search does not find archived notes.

### What Bear gives a chaotic user

Bear asks for no decision at capture, because a tag is optional and is part of the text.
A note has no single location, so the user cannot put it in the wrong location.
The search operators find the unsorted rest: `@untagged`, `@untitled`, `@empty`, and `@lastXdays`.
Search works offline and marks the matches.
Bear and Checkvist each have a Model Context Protocol (MCP) server for AI assistants now.

### Sources for Bear

- https://bear.app/
- https://blog.bear.app/2023/07/bear-2-is-here/
- https://blog.bear.app/2023/08/learn-about-our-new-custom-font-bear-sans/
- https://blog.bear.app/2023/10/encryption-bear-and-your-private-data/
- https://bear.app/faq/how-to-use-tags-in-bear/
- https://bear.app/faq/how-to-search-notes-in-bear/
- https://bear.app/faq/how-to-link-notes-together/
- https://bear.app/faq/export-your-notes/
- https://bear.app/faq/where-are-bears-notes-located/
- https://bear.app/faq/syncing-privacy/
- https://bear.app/faq/how-does-encryption-in-bear-work-under-the-hood
- https://bear.app/faq/how-to-encrypt-lock-notes-with-bear/
- https://bear.app/faq/bear-web-requirements-and-limitations/
- https://bear.app/faq/command-line-interface/
- https://bear.app/faq/features-and-price-of-bear-pro/
- https://www.macstories.net/news/shiny-frog-releases-bear-2-0/
- https://thesweetsetup.com/apps/the-best-note-taking-apps-for-ios/
- https://community.bear.app/t/bear-is-not-good/18909
- https://en.wikipedia.org/wiki/Bear_(app)

## Checkvist

Checkvist is a web outliner and task list with a keyboard for each action.
The first beta was in 2008.
Checkvist is the model for the outliner of chaoz.

### What Checkvist does best

These properties make the outliner good:

- Each action has a key. A user calls it "the most keyboard-centric web app" that they used.
- The keyboard changes the structure quickly: add below, above, or as a child, indent, move, and select many items.
- Pasted text with many lines becomes items, and the indentation becomes the hierarchy.
- The user sets attributes in the text: `#tag`, `^due`, `!1` to `!9` for priority, and dates such as `^next friday`.
- The user can focus on one branch, and can collapse the list to an exact depth.
- A filter works in one list, and a search works across all lists, with the same syntax as the entry.
- Items hold Markdown, tables, code blocks, notes, and links with backlinks.
- The data is open: export as Markdown, OPML, and plain text, and an API.

### How Checkvist does it

The model is the code editor, and the stated goal is minimal UI and speed of work.
Checkvist has two modes.
In navigation mode a letter is a command, and in edit mode the user changes the text.
Two modes make two-letter commands possible without a modifier key.
The commands are mnemonic and come in families: `dd` due, `tt` tags, `nn` note, `g` for go, `c` for clear.
Each node is one type: an outline node that can also be a task.
A command finder opens with `Shift Shift` and lists more than 100 actions.
The vendor added the finder because the user had to remember all the shortcuts.
Details stay hidden until a key shows them: notes, completed items, and the header.

### Shortcuts of Checkvist

The table shows the shortcuts that an outliner of this type needs.
The source is the official shortcut reference.
The key for "complete" was not clear in the source (unconfirmed).

| Action | Keys |
|---|---|
| Add below, above, child | `Enter`, `Alt Enter`, `Shift Enter` |
| Indent, outdent | `Tab`, `Shift Tab` |
| Edit | `ee` or `F2` |
| Collapse, expand | `Left`, `Right` |
| Collapse to level N | `ec1` to `ec9` |
| Focus on branch, back to parent | `Shift Right`, `Shift Left` |
| Move in level | `Ctrl Up`, `Ctrl Down` |
| Move one step | `Ctrl Alt Up`, `Ctrl Alt Down` |
| Move to other list | `mm` |
| Select adjacent, all | `Shift Up` or `Shift Down`, `Ctrl a` |
| Duplicate, undo | `Ctrl d`, `Ctrl z` or `uu` |
| Delete | `Del` |
| Priority color, no color | `1` to `9`, `0` |
| Due date, today, tomorrow, clear | `dd`, `td`, `tm`, `cd` |
| Tags, clear tags | `tt`, `ct` |
| Note, show notes | `nn`, `sn` |
| Search or filter | `/` or `ff` |
| Go to list or item | `ll` |
| Back, forward | `g Left`, `g Right` |
| Hide completed | `hc` |
| Command finder | `Shift Shift` |

### Where Checkvist is weak

These weak points matter for chaoz:

- Checkvist is a web app. It has no native desktop app, and the mobile app is a web app with fewer functions.
- A large list is slow. A user with some thousand items got browser warnings, and the developer keeps lists below 3,000 items (2021).
- Checkvist has no end-to-end encryption and had no near plans for it (2020).
- Users call the appearance functional but not pretty.
- The number of shortcuts is a load on memory, the makers say.
- Some users found Workflowy and Dynalist faster to respond (2017 and 2018).

### Sources for Checkvist

- https://checkvist.com/about
- https://checkvist.com/features
- https://checkvist.com/help
- https://checkvist.com/auth/help
- https://checkvist.com/auth/api
- https://checkvist.com/auth/faq
- https://checkvist.com/auth/mobile
- https://checkvist.com/auth/pricing
- https://discuss.checkvist.com/t/handling-of-large-lists/396
- https://discuss.checkvist.com/t/encrypt-a-list-contents/283
- https://www.websiteplanet.com/blog/checkvist-interview
- https://outlinersoftware.com/topics/viewt/8230
- https://news.ycombinator.com/item?id=33222679
- https://en.wikipedia.org/wiki/Checkvist

## What chaoz takes

The table maps each concept to a verdict.
The last column names the principle or the phase in [principles.md](principles.md) that holds the concept.
A concept with the verdict "later" has no phase yet.

| Concept | From | Verdict | Reason | Where |
|---|---|---|---|---|
| Outline as the data structure | Org mode, Checkvist | Taken | One tree holds notes and tasks | Principle 4, phase 2 |
| One item type, a node can be a task | Checkvist, Org mode | Taken | No decision about type at capture | Principle 4 |
| Views are queries, items stay in place | Org mode | Taken | The user does not file, the tool finds | Principle 3 |
| Capture now, refile later | Org mode | Changed | Refile is optional for all time, and capture needs no template | Principle 2 |
| Agenda over registered files | Org mode | Changed | Each item is in each query, with no registration | Principle 3 |
| Overdue items that collect | Org mode | Left out | The "wall of shame" stops a chaotic user | Principle 2 |
| User-defined task states | Org mode | Later | Open and done are sufficient for the outliner | Tickets |
| Scheduled, deadline, repeaters | Org mode, Checkvist | Later | Dates come with the smart syntax | After phase 2 |
| Clocking, Babel | Org mode | Left out | Not necessary for the goal | Non-goals |
| Plain text as the store | Org mode | Changed | The store is a database for speed, and plain text is an export | Principle 8 |
| Configuration in a programming language | Org mode | Left out | The tool must work with its defaults | Principle 2 |
| Own font, reading controls, themes | Bear | Taken | Bear is the bar | Principle 6 |
| Markdown styled while you type | Bear | Taken | The text stays plain and looks finished | Principle 6, phase 1 |
| Tags in the text, no folders | Bear, Checkvist | Taken | A tag is optional and needs no dialog | Principle 2 |
| Search operators for the unsorted rest | Bear | Taken | Search finds what the user did not sort | Principle 3 |
| `[[` links and backlinks | Bear, Checkvist | Later | Useful, not in the first scope | After phase 2 |
| Local store not encrypted, titles readable in sync | Bear | Changed | The server sees no title, no tag, and no text | Principle 8 |
| Sync only through one vendor cloud | Bear | Changed | chaoz has its own relay server | Principle 8 |
| Key for each action | Checkvist | Taken | The mouse is never necessary | Principle 5 |
| Navigation mode with two-letter commands | Checkvist | Taken | Mnemonic commands without modifier keys | Principle 5, phase 2 |
| Command finder | Checkvist | Taken | The user does not have to remember the shortcuts | Principle 3 |
| Attributes in the text: `#`, `^`, `!` | Checkvist | Later | Same syntax for entry and search | After phase 2 |
| Paste text as a hierarchy | Checkvist | Taken | The fastest bulk entry | Phase 2 |
| Focus on a branch, collapse to depth | Checkvist | Taken | Core of the outline mode | Phase 2 |
| Reports of slow large lists | Checkvist | Changed | chaoz has a speed budget for 10,000 items | Principle 1 |
| MCP server for AI assistants | Bear, Checkvist | Taken | Each AI client can use the same tools | Principle 9 |
