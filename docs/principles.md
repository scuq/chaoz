# chaoz: plan and principles

## BLUF

chaoz is one fast store for the notes, outlines, tickets, and drawings of one person who is not organized.
The project has no code yet.
Four decisions are fixed: local-first data, a Rust core with a Swift app, provider-neutral AI on the client, and Markdown as the text format.
The first scope is a notepad and an outliner with a grayscale interface and selective color.
Test each feature against the principles before you file it.

## Goal

chaoz does what Org mode does, for a person who does not keep order and does not use Emacs.
The user puts everything in one store and finds it again through search, not through structure.
The user is one person with many devices, and with private and work material in the same tool.
The models are Org mode for the concepts, Bear for the appearance, and Checkvist for the outliner.
[research.md](research.md) gives the facts about the three tools.

## Fixed decisions

The owner of the project made these decisions before this document.
Each decision gets an architecture decision record when the first features are filed.

### Local-first data

Each client holds all item text and metadata and does search, load, and save on the device.
A client can download large attachment originals on demand.
The server passes encrypted changes between the devices and keeps them.
The server never sees plain text, also not titles or tags.
The only plain data on the server are accounts, devices, sizes, and the times of reminders.
Sync starts and runs with no action from the user.

### Rust core and native apps

One core in Rust holds the store, the search, the sync, and the encryption.
The command-line tool and the server are built from the same core.
The macOS app is native Swift on top of the core, and macOS is the first platform.
Each later platform gets its own native interface on the same core.

### AI on the client

The AI runs on the client with the subscription of the user, never on the server.
chaoz is neutral to the provider from the first version of the AI function.
An adapter starts a local agent tool, for example Claude Code, Codex, or Gemini CLI.
chaoz gives the agent tools to search, read, and write items.

### Markdown as the text format

The text of an item is Markdown: CommonMark with task lists, tables, and strikethrough.
The user knows Markdown, each AI model writes it, and pasted text from other tools is usually Markdown.
chaoz adds a small number of marks in the text, such as `#tag` and `[[link]]`, and no more syntax of its own.
The structure is not in the text: the tree, the state, the dates, and the tags of an item are fields in the store.
Thus one incorrect character cannot break an outline, which is a weak point of Org mode.
Djot is a newer format that a parser reads faster, but few people and few tools know it.

## Principles

Each principle has a test.
A feature that fails a test is changed or is not built.
The numbers in principle 1 are proposals, and a measurement on the first prototype sets the initial budgets.

### 1. Speed comes first

Speed is the first requirement, before each function.
The user never waits for the tool, and the interface never blocks on the disk or the network.
The budgets apply to a store of 1,000,000 items on a current Mac:

| Action | Budget |
|---|---|
| Cold start until the user can type | 300 ms |
| Key press until the character shows | 16 ms |
| Open an item of 100,000 words | 50 ms |
| Search results after each key press | 50 ms |
| Structure command in an outline of 10,000 items | 16 ms |
| Save to the local store | 10 ms, in the background |
| Change shows on a second online device | 2 s |

The typing budget applies to paragraphs of up to 2,000 words (ADR-006).
Bear's vendor reports 55 ms to open a 94,000-word note.
A Checkvist discussion reports slowdowns with lists of several thousand items.
These observations come from different workloads.
Test: add each benchmark in the phase that introduces its action.
Run the active benchmarks with each build on the reference Mac.
A build that breaks an active budget fails.

### 2. Capture now, sort later or never

A new item needs no title, no folder, no type, and no tag.
The user starts the app or presses one global key and types.
Structure is an offer: the user can add a tag, a parent, or a date at each later time.
The tool never shows a list that grows as a reproach, such as a count of overdue items.
The tool works with its defaults, with no configuration.
Test: from the global key to the first typed character, the user makes zero decisions.

### 3. Search replaces order

The user finds things, and does not file them.
One global search covers each item of each type, with no registration and no index command.
One palette, `Cmd+K` on macOS and `Ctrl+K` on other platforms, finds each item and each command.
Search operators find the unsorted rest, for example items with no tag or items of the last seven days.
A list in chaoz is a query on the store, so an item never has to move to show in a view.
Test: the user reaches each item and each command from the palette with the keyboard only.

### 4. One store, a small number of excellent modes

All material is in one store with one item type.
An item is a node in a tree and has text.
A note is an item with long text, an outline is a tree of items, and a task is an item with a state.
The text of a note is not split into items. A named part of the text is a subitem in a derived index (ADR-002).
A mode is a view with its own keys for one type of work: the notepad, the outliner, and later tickets and drawings.
A mode must be as good as the best tool for that work, or it is not built.
Test: the user opens the same item in each mode that applies, and no mode has a store of its own.

### 5. A key for each action

The keyboard does each action, and the mouse is never necessary.
The outliner has a navigation mode, where one or two letters are a command, and an edit mode.
The commands are mnemonic and come in families, as in Checkvist.
The palette shows the key of each command, so the user learns the keys while they work.
Test: an automatic test finds each command in the palette, and each command has a key or a palette entry.

### 6. Native with a noir interface

The app uses the native text and window system of each platform.
Bear sets the bar for the editor and layout:

- One text font, selected for long text, with true italics.
- User controls for font size, line height, and line width.
- A light and a dark theme from the start.
- Markdown that is styled while the user types, with an option to hide the Markdown characters.
- A layout of three panes at most, where each pane can hide.

The noir reference is the selective color of *Sin City*.
Both themes use grayscale for the app interface.
The dark theme uses near-black backgrounds and light text.
The light theme uses warm white backgrounds and charcoal text.
Use type, space, and thin borders to make the editor and outline the visual focus.
Use one accent for active controls and reserve distinct status colors for states that need attention.
Show keyboard focus with an outline and identify each actionable status with a label and an icon.
Keep the original colors of user content such as screenshots and drawings.

Test: review each screen in both themes and in grayscale.
Make sure text stays legible, keyboard focus stays visible, and each actionable status is clear.

### 7. The command-line tool is equal to the app

The command-line tool and the app call the same core, so each has the same data and the same search.
Each function of the core gets a command before or together with its screen.
The output has a format for people and a format for programs.
The AI tools of principle 9 are built on the same commands.
Test: a script can do each data operation that the app can do.

### 8. Local-first, encrypted, and synced with no user action

Capture, editing, search, and export of local items work offline.
Opening an attachment original offline requires a local copy.
The client encrypts each change before it leaves the device.
The server keeps and passes only encrypted data, and holds no key.
Sync needs no button, and a conflict never asks the user a question while they write.
The merge of moves, fields, and text is in ADR-004.
The store is one SQLite database with FTS5 for the search (ADR-001), for speed.
An export to Markdown and OPML is always available.
Test: with the network off, capture, edit, search, and export local items.
Open a local attachment and check that a remote attachment reports that it needs a connection.
Inspect a server dump for item titles, tags, and text.

### 9. AI helps on the client and is never necessary

The AI helps the user write, find, and sort.
chaoz works fully with no AI, and no function depends on it.
The AI runs through the agent tool and the subscription of the user, and the server takes no part.
chaoz gives its tools to the agent through one interface for all providers.
The AI changes data only through the same commands as the user, and the user can undo each change.
Test: the same request works with two different agent tools, and one undo brings back the old state.

## Architecture

The core is one Rust library, and each program is a thin layer on it.

```
+-------------+   +-------------+   +--------------------+
| macOS app   |   | CLI         |   | AI adapter         |
| (Swift)     |   | (Rust)      |   | (local agent tool) |
+------+------+   +------+------+   +---------+----------+
       |                 |                    |
       +--------+--------+--------------------+
                |
       +--------v----------------------------+
       | core (Rust)                         |
       | store | search | sync | encryption  |
       +--------+----------------------------+
                | encrypted changes only
       +--------v--------+
       | relay server    |
       | (Rust, no keys) |
       +-----------------+
```

The Swift app calls the core in the same process through UniFFI (ADR-003) and holds no data of its own.
The AI adapter starts the agent tool of the user and gives it the tools of the core.
Only encrypted changes go from the core to the relay server.
The server knows accounts and devices, and it cannot read an item.

## Non-goals

chaoz does not do these things:

- Work in a team. One person uses a store.
- A web app. A thin client contradicts principle 8.
- Org syntax or Org files as the store.
- A plugin system or configuration in a programming language.
- Time records and code that runs in a note.
- AI that runs on the server.
- A method. chaoz does not teach the user to be organized.

## Phases

Phase 1 and phase 2 are the first scope.
The later phases show the direction, and their order can change.

### Phase 1: notepad

Phase 1 gives a tool that replaces a text editor for quick notes.
The user starts the app and types, and the app saves each change with no command.
The scope is:

- The core with the local store and the item type.
- The macOS app with a note list and the editor with styled Markdown.
- A global shortcut that opens capture with focus in the editor.
- The global search and the palette for items and commands.
- The command-line tool: add, list, show, search, and export.
- The cold start, typing, item open, search, and local save benchmarks of principle 1.

Phase 1 is complete when the owner uses chaoz for all quick notes for two weeks.
During that trial, capture an untitled note with the global shortcut.
Restart the app and find the note by its text with the palette.

### Phase 2: outliner

Phase 2 gives the outline mode on the same items.
The scope is:

- The tree: add below, above, and as a child, indent, outdent, and move.
- The navigation mode and the edit mode with two-letter commands.
- Collapse, expand, collapse to a depth, and focus on a branch.
- Selection of many items, duplicate, delete, and undo.
- A done state for each item, and a key that hides done items.
- Paste of text with indentation as a hierarchy, and export to OPML and Markdown.

Phase 2 is complete when the owner moves the lists from Checkvist to chaoz.
Use the palette to find a note from quick capture and move it into an outline.
Open it again in the notepad and check that both modes show the same item and text.

### Later phases

The later phases are, in the planned order:

1. Depth for search: operators, tags in the text, dates in the text, and saved searches.
2. Reminders on each item.
3. The relay server, the sync, and a second device.
4. The AI adapter and the tools for the agent.
5. The drop zone for screenshots, files, and pasted text.
6. Tickets: states that the user defines, and views by state.
7. Drawings.
8. More platforms.

### Tasks and reminders

Each item in each note or outline can be a task, so tasks stay where the user wrote them.
One view shows all open tasks of the store, because a view is a query (principle 3).
The user sets a reminder on an item with one key and selects a suggestion in plain words, for example "tomorrow evening".
The core calculates the suggestions and reads typed dates with no AI, inside the search budget of principle 1.
Each device holds all data, so a device that is awake schedules the notification itself, also offline.
The server also holds each reminder, so that a device that sleeps gets it.
The client sends the server two things: the time in plain form, and the text in encrypted form.
At that time the server sends a push message with the encrypted text, and the device decrypts and shows it.
Thus the server knows when a reminder is due, and it cannot read what the reminder says.

### Drop zone

The drop zone takes all material with zero decisions: a screenshot, a file, or pasted text.
Each drop becomes an item with the original as an attachment, and the item is in the search immediately.
The device reads the text of an image with the text recognition of the system, with no AI and no network.
The AI of principle 9 is an offer on top: it can give a title, find dates and tasks, and suggest tags.
The user accepts or refuses each suggestion, and the dropped original stays unchanged.
An attachment can be large.
The client encrypts it in parts before the upload, and the server keeps only the encrypted parts.
Thus a copy of the server files, a stopped server, or a server with no client online shows no content.
The text of each item, and the recognized text of each image, is on each device.
A device with a small disk can download a large original from the server on first open.
If the device is offline, show that the original needs a connection and keep its item searchable.

## Open questions

Each question becomes an architecture decision record before the phase that needs the answer.

| Question | Necessary before |
|---|---|
| Which syntax gives a part of a note a name, so that it becomes a named subitem (ADR-002)? | Depth for search |
| Can a task line in a note have a state in the store and a reminder? | Reminders |
| How does the editor hide the Markdown characters and keep the cursor movement correct? | Phase 1 |
| Does the client encrypt the local store, or does the disk encryption of the system do that? | Sync |
| How does the user recover the key on a new device, and what happens when all devices are lost? | Sync |
| Which push service does each platform use, and how does the device decrypt a push message? | Reminders with sync |
| Which size limit and which part size do attachments have? | Drop zone |
| Is the tool interface for the agent the Model Context Protocol (MCP)? | AI adapter |
| Which format do drawings have? | Drawings |
