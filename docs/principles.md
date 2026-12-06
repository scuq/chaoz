# chaoz: plan and principles

## BLUF

chaoz is one fast store for the notes, outlines, tickets, and drawings of a person who is not organized.
The notepad, the outliner, and the command-line tool work.
The server syncs, shares, and keeps versions of notes, and AI agents work on notes through MCP.
Each phase waits for the trial of the owner, which the section "Phases" gives.
The owner fixed four decisions, which the section "Fixed decisions" gives.
Test each feature against the principles before you file it.

## Goal

chaoz does what Org mode does, for a person who does not keep order and does not use Emacs.
The user puts everything in one store and finds it again through search, not through structure.
The user is one person with many devices, and with private and work material in the same tool.
A user can share single notes with other users, and can let AI agents work on notes (ADR-026, ADR-030).
The models are Org mode for the concepts, Bear for the appearance, and Checkvist for the outliner.
[research.md](research.md) gives the facts about the three tools.

## Fixed decisions

The owner of the project made these decisions before this document.
The architecture decision records give the details: ADR-026 and ADR-031 for the data, ADR-010 for the core, ADR-030 for the AI, and ADR-012 for Markdown.

### Local-first data with a server that reads the notes

Each client holds all item text and metadata and does search, load, and save on the device.
A client can download large attachment originals on demand.
chaoz works with no server.
The server is a service for many users on the public internet (ADR-026).
It holds a readable copy of each synced note, so that it can check rights, share notes between users, keep versions, and serve AI agents.
All traffic uses TLS, and all note data is encrypted on the disk of the server.
The operator of a server can read the notes on it, so a user can run a server of their own.
Sync starts and runs with no action from the user.

### Rust core and native apps

One core in Rust holds the store, the search, the sync, and the tools for AI agents.
The command-line tool and the server are built from the same core.
The macOS app is native Swift on top of the core, and macOS is the first platform.
Each later platform gets its own native interface on the same core.

### AI through the provider of the user

The AI runs at the provider with the subscription of the user.
The server runs no model and holds no key of a provider (ADR-030).
chaoz is neutral to the provider: its one interface for agents is the Model Context Protocol (MCP).
An agent on the internet, for example ChatGPT or Claude, connects to an MCP endpoint that the user makes on the server.
An agent that supports only local connections, for example Claude Code, uses the same tools through the client.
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
A platform with no native app uses the web client, which the server serves under `/app` and which the user installs as a web app (ADR-034).
The web client has the same look and the same functions, on the same core, and the budgets of principle 1 apply to it.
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

### 8. Local-first, synced with no user action, and shared by choice

Capture, editing, search, and export of local items work offline.
Opening an attachment original offline requires a local copy.
Each change travels with TLS, and the server encrypts all note data on its disk (ADR-027).
The server reads the notes while it runs, and its key is not on the data disk.
Sync needs no button, and a conflict never asks the user a question while they write.
The merge of moves, fields, and text is in ADR-004.
A note is private until its owner shares it.
The owner shares a note with a user as read-only or read-write, and the server holds each user to that role (ADR-029).
Each note has versions, so that the user can bring back the state before a change of a member or an agent.
The store is one SQLite database with FTS5 for the search (ADR-001), for speed.
An export to Markdown and OPML is always available.
Test: with the network off, capture, edit, search, and export local items.
Open a local attachment and check that a remote attachment reports that it needs a connection.
Inspect a copy of the server data directory for item titles, tags, and text.
With a second account, try to read and to change a note that is not shared, and a note that is shared read-only.

### 9. AI helps through the tools of chaoz and is never necessary

The AI helps the user write, find, and sort.
chaoz works fully with no AI, and no function depends on it.
The AI runs through the subscription of the user at a provider, and the server runs no model.
chaoz gives its tools to the agent through one interface for all providers: MCP, on the server and on the client (ADR-030).
The user decides what an agent can reach: each MCP endpoint has a scope of notes and rights.
A new endpoint reads only and sees no shared note.
A note can ask for help, and an agent can do the work while each device of the user is off.
The AI changes data only through the same commands as the user.
Each change of an agent is a version of the note, and the user can bring back the version before it.
Test: the same request works with two different agents, and one restore brings back the old state.
A call outside the scope of an endpoint fails.

## Architecture

The core is one Rust library, and each program is a thin layer on it.

```
+-------------+   +-------------+        +----------------------+
| macOS app   |   | CLI         |        | AI agents            |
| (Swift)     |   | (Rust)      |<-------+ local: Claude Code   |
+------+------+   +------+------+  MCP   +----------------------+
       |                 |
       +--------+--------+
                |
       +--------v----------------------------+
       | core (Rust)                         |
       | store | search | sync | agent tools |
       +--------+----------------------------+
                | TLS, through a reverse proxy on port 443
       +--------v----------------------------+        +------------------+
       | chaoz-server (Rust, the same core)  |<-------+ AI agents        |
       | accounts | rights | versions        |  MCP   | remote: ChatGPT, |
       | encrypted store | MCP endpoints     |  OAuth | Claude           |
       +-------------------------------------+        +------------------+
```

The Swift app calls the core in the same process through UniFFI (ADR-003) and holds no data of its own.
The server is one binary on the same core (ADR-027).
It runs behind a reverse proxy, which has the public certificate.
The server encrypts the traffic from the proxy with a certificate of its own, and encrypts its store on the disk.
Each user and each agent signs in through OAuth (ADR-028).
A remote agent connects to an MCP endpoint of the server.
A local agent starts the command-line tool as its tool server.

## Non-goals

chaoz does not do these things:

- A team workspace. Users share single notes, and chaoz has no channels, no roles of an organization, and no shared folders.
- A thin web client for notes, which keeps the notes only on the server: it contradicts principle 8. The web client under `/app` keeps all notes on the device and works offline (ADR-034).
- Org syntax or Org files as the store.
- A plugin system or configuration in a programming language.
- Time records and code that runs in a note.
- A model that runs on the server, or a server that pays for a provider.
- A method. chaoz does not teach the user to be organized.

## Phases

Phase 1 and phase 2 are the first scope.
The later phases show the direction, and their order can change.

The state of each phase:

| Phase | Features | Open |
|---|---|---|
| 1: notepad | All built | The trial of the owner |
| 2: outliner | All built | The trial of the owner |
| 3: server | All built | A test with real agents and a server on the internet |
| Later phases | None built | The order of the phases |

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

### Phase 3: server

Phase 3 gives the server for sync, sharing, and AI agents (ADR-026 to ADR-031).
The scope is:

- One store for each user on the server, and the sync of note batches.
- Accounts, sign-in, and OAuth for devices and agents.
- Sync of the app and the command-line tool with no action from the user.
- Images and attachments in notes.
- Shares of a note, read-only or read-write.
- Versions of a note: history, compare, and restore.
- MCP endpoints of the server, and `chaoz mcp` on the Mac.
- A help request on a note that an agent answers.

Phase 3 is complete when two different agents do the same request on a note of the owner.
Do the request once through the server and once through `chaoz mcp`.
Then restore the version before each change.

### Later phases

The later phases are, in the planned order:

1. Depth for search: operators, tags in the text, dates in the text, and saved searches.
2. Reminders on each item.
3. The drop zone for screenshots, files, and pasted text.
4. Tickets: states that the user defines, and views by state.
5. Drawings.
6. More platforms.

### Tasks and reminders

Each item in each note or outline can be a task, so tasks stay where the user wrote them.
One view shows all open tasks of the store, because a view is a query (principle 3).
The user sets a reminder on an item with one key and selects a suggestion in plain words, for example "tomorrow evening".
The core calculates the suggestions and reads typed dates with no AI, inside the search budget of principle 1.
Each device holds all data, so a device that is awake schedules the notification itself, also offline.
The server also holds each reminder, so that a device that sleeps gets it.
At that time the server sends a push message to the devices of the user.

### Drop zone

The drop zone takes all material with zero decisions: a screenshot, a file, or pasted text.
Each drop becomes an item with the original as an attachment, and the item is in the search immediately.
The device reads the text of an image with the text recognition of the system, with no AI and no network.
The AI of principle 9 is an offer on top: it can give a title, find dates and tasks, and suggest tags.
The user accepts or refuses each suggestion, and the dropped original stays unchanged.
An attachment can be large.
The client uploads it in parts, and the server seals each attachment on its disk (ADR-027).
Thus a copy of the server files shows no content.
An agent with the right to read the note can get the image, for example to read its text (ADR-030).
The text of each item, and the recognized text of each image, is on each device.
A device with a small disk can download a large original from the server on first open.
If the device is offline, show that the original needs a connection and keep its item searchable.

## Open questions

Each question becomes an architecture decision record before the phase that needs the answer.
ADR-014 answers how the editor hides the Markdown characters.
ADR-031 answers the encryption of the local store: the clients use the disk encryption of the system.
The sync client sends an attachment in parts of 4 MiB.

| Question | Necessary before |
|---|---|
| Which syntax gives a part of a note a name, so that it becomes a named subitem (ADR-002)? | Depth for search |
| Can a task line in a note have a state in the store and a reminder? | Reminders |
| Can a note stay on one device only, so that the server never gets it? | Drop zone |
| Which push service does each platform use? | Reminders with sync |
| Which size limit does one attachment have? | Drop zone |
| Which format do drawings have? | Drawings |
