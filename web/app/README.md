# chaoz web client - the notes of chaoz in a browser

## BLUF

The web client shows the notes of a local store in a browser, on the same core as the app.
The server `chaoz-server` serves it under `/app`, and the user can install it as a web app.
It has the views, the tags, the note list, an editor with Markdown styled while you type, and the outline of a note with the keys of the app. It signs in to the server as a device of the user and syncs the notes with no user action.
Run `build.sh`, then `test.sh`.

## Usage

    ./build.sh [--bench]
    ./test.sh [--bench]
    npm run dev
    node test/serve.mjs [PORT]

`build.sh` builds the client into `dist/`.
`build.sh --bench` also builds `core/pkg-bench`, the core with the benchmarks of principle 1.
`test.sh` builds the client and runs `test/e2e.mjs` in Chrome, Firefox, and WebKit.
`test.sh --bench` also runs the benchmarks of principle 1 on the core of the client, with `web/spike/bench/run.mjs`.
`npm run dev` starts the Vite development server.
`node test/serve.mjs` serves `dist/` on `http://127.0.0.1:8770/app/` with the headers of the server, or on the port `PORT`.

## Description

The client is Svelte 5 with Vite.
`core/` is the Rust crate `chaoz-web-core`. It builds the core of chaoz as WebAssembly.
The core runs in a dedicated worker, with SQLite on the origin private file system (OPFS) of the browser.
The page thread never touches the store: it sends each request to the worker.

The pages in `src/` are the sidebar with the views and the tags, the note list, and the editor of one note.
The list shows the title, two lines of the text, and the date of each note.
The editor is CodeMirror 6 (F053): `src/lib/styler.js` gives the styles of one line, and `src/editor.css` has the type scale and the colors. The Mac app shows the same editor and outline in a web view (ADR-041, ADR-042), so a change here changes both clients.
The editor styles each line when it draws it, so the first frame has the styles at each place of a long note.
Each change saves in the worker as one splice, and the list shows the new title soon after.
`Alt+N`, or the button with the plus sign, makes a note. `Alt+H`, or the button in the header of the note, hides the Markdown characters outside the line of the cursor (ADR-014), and the option stays in the browser.
A browser keeps `Cmd+N` and `Ctrl+N` for itself, so the client cannot use the key of the app.
An image of an attachment shows under its line. A pasted or dropped file becomes an attachment, and its address goes into the text.
The editor adds one style element to the page. The policy of the page allows it by a value that the server makes new for each answer.
Several tabs and windows of one browser use the same store (F050).
One worker of the browser can hold the store, so the tab that holds the Web Lock `chaoz-store` owns it and runs the worker.
Each other tab sends its calls to that tab on a broadcast channel, and a change in one tab shows in each tab.
The owner gives the store up when its page closes, and when its page hides while a visible tab waits: the worker closes the store, and the next tab opens it.
`src/lib/store.js` has this.

The field over the list searches the notes with the search of the core, after each key (F055). A row of a search shows the text around the match, and its note opens at the match, with the match selected.
The palette on `Ctrl+K`, and `Cmd+K` on a Mac, finds each note and each command of the client and shows the key of each command. The keys of the client use `Alt`, because a browser keeps keys such as `Ctrl+N`: `Alt+N` new note, `Alt+F` search, `Alt+H` hide the Markdown characters.
Settings, on `Alt+,` or the button below the sidebar, has the settings of the app (F064): the theme (System, Light, or Dark), the font size, the line height, and the line width of the text, and the Markdown option. The browser keeps them. The quick capture keys of the app are global keys of macOS, so the web client does not have them.
Settings also shows the account, with a link to the account page of the server, and the AI endpoints of the user on the server, as Settings › AI Endpoints of the app: make an endpoint with a name, a scope, and rights, copy its address, make or stop its long token, show the log of the agent calls, turn it off, and delete it.
The list draws only the rows near the screen. It gets the ids of all notes of the view and the rows of the notes near the screen, so a store with many notes costs no more than a small one.

An attachment of a note is one file on OPFS in the directory `.chaoz-files`, with the hash of its bytes as its name (F051).
The worker writes the file, and each tab reads it, so the list and the note show the images of a note with no network.
`src/lib/files.js` has this. The images show above the text of the note until the editor shows them in the text.

The client runs with persistent storage, or as an installed app (ADR-036).
At each start it asks the browser with `navigator.storage.persist()`, before it opens the store.
In a tab with the answer no, the client opens no store, starts no worker, and keeps no files.
It shows one page that gives the reason and the steps to install the client in this browser, with a button to try again.
`src/lib/gate.js` has the question, the test for an installed app, and the steps for each browser.
Safari and Chrome give persistent storage to no page in a tab and ask no question, so the user must install the client there. Firefox asks the user.
Safari gives persistent storage also to no installed app, so an installed app runs without it.

The service worker `src/sw.js` keeps the files of the client, so that the client starts with no network.
`public/manifest.webmanifest` lets the user install the client as a web app.

The commands of the editor make the same text as in the app (F056): `src/lib/commands.js` has the edits, and `test/commands.test.mjs` has their cases. Bold and italic are on `Cmd+B` and `Cmd+I` on a Mac and `Ctrl+B` and `Ctrl+I` else, Done or open on `Cmd+Return` or `Ctrl+Enter`. The other commands use `Alt`, because a browser keeps the keys of the app, such as `Cmd+L` and `Cmd+1`: `Alt+1` to `Alt+3` headings, `Alt+0` normal text, `Alt+T` task, `Alt+8` bulleted list, `Alt+Q` quote, `Alt+E` code, `Alt+S` strikethrough, `Alt+L` link, and `Alt+G` table. The palette lists each command with its key.
Return continues a list, a task list, and a quote, and Return in an empty item ends it.
A table draws as a table when the cursor is not in it. A click on it, or the cursor, shows its text.
A new note that stays empty is used again for the next new note, and it goes to the trash when the user leaves it.

A note with items opens as an outline, and a note without items in the editor (F058, ADR-023).
`Alt+O`, the button with the mode in the header, or the palette makes a text note an outline, and an outline a text note: the lines after the title become items, or the items become a Markdown list after the text and go to the trash.
The title row of the outline shows the first line of the note. An edit of it keeps the rest of the text.
The outline works as in the app (ADR-020). It opens in the command mode, with the first item selected:

| Key | Command mode |
|---|---|
| Return, Alt+Return, Shift+Return | Add an item below, above, or as a child, and edit it. On the title row, add its first child |
| F2, a double-click | Edit the item |
| Up, Down | Select the item above or below. With Shift, select more items |
| Shift+click, a drag across rows | Select adjacent items |
| Cmd+A (Ctrl+A else) | Select all rows |
| Left, Right | Collapse or expand the branch. Left on an item with no open branch selects its parent |
| 1 to 9, 0 | Collapse to that depth, expand all |
| Shift+Right, Shift+Left | Focus on the branch, with the path to it over the rows; go back one level. A click on the path goes to that item |
| Tab, Shift+Tab | Indent or outdent |
| Cmd+Shift+Up and Down (Ctrl+Shift else) | Move the item one step, also into the end of the item above or the start of the item below |
| Space, Cmd+Return (Ctrl+Enter else), a click on the box | Mark a task done or open. A plain item becomes a done task |
| Alt+T | Make the items tasks, or plain items again. A browser keeps Cmd+Shift+T, the key of the app |
| Alt+D | Hide or show the done items in each outline. The setting stays in the browser |
| Delete, Backspace | Move the items and their branches to the trash |
| Cmd+D (Ctrl+D else) | Duplicate the items with their branches |
| Cmd+Z (Ctrl+Z else) | Undo the last command of the outline, up to 100 steps back. In the edit, Cmd+Z undoes the typing |

The letters of the app (F013) are commands too: `j` `k` select, `J` `K` select more, `h` `l` collapse and expand, `g g` `G` the first and the last row, `i` `a` `e e` edit at the start or the end, `o` `O` add below or above, `d d` trash, `y y` copy as Markdown, `y p` duplicate, `p` paste the lines of the clipboard as items, `> >` `< <` indent and outdent, `t t` task, `m j` `m k` `m t` `m b` move down, up, to the top, and to the end, `z c` `z o` `z M` `z R` collapse, expand, collapse all, expand all, `z d` hide done items, `f f` `f u` focus on the branch and go back, `g o` open the item as a note, and `u` undo.

In the command mode, Cmd+C (Ctrl+C) copies the selected items as a Markdown list with their tasks and levels, and Cmd+V (Ctrl+V) pastes the lines of the clipboard as items below the selected item. An indent of two spaces or a tab is one level, and `- [ ]` and `- [x]` give a task. Undo takes back a paste.
The palette commands "Export the note as Markdown" and "Export the note as OPML" give the note with its items as a file (`src/lib/export.js`). The text is the same as the export of the Mac app.
While the outline waits for the second letter, the foot of the outline shows the first one. Escape drops it, and after 1.5 s the next letter starts again.
The palette lists each command of the outline with its key.

| Key | Edit mode |
|---|---|
| Return | End the edit. In an item that Return added, add the next item |
| Escape | End the edit. An empty item that Return added goes away |
| Shift+Return | A new line in the item |
| Alt+Return | Split the item at the cursor |
| Up, Down at the edge of the text | Go into the row above or below |
| Backspace at the start | Merge the item into the row above |
| Tab, Shift+Tab | Indent or outdent. In the title row, Tab is a tab |

The rows are a list that the client draws (ADR-038). Only the rows near the screen are in the page, and only the row in the edit has an editor. The other rows are HTML with the styles of the editor.
The page keeps a copy of the outline. A command changes the copy at once and sends its steps to the worker, which runs them in one batch of the store, in the order of the commands. If the store refuses a step, the outline shows the store again and says so.
`src/lib/outline.js` has the model, `src/OutlineView.svelte` the rows and the keys, `src/lib/outlinekeys.js` the letters and the commands for the palette, and `src/lib/rowtext.js` the HTML of a row.
A change of the outline in a different tab or on a different device shows in the outline. The expanded branches, the selection, and the edit stay.

The store is empty at the first start, and the notes of a user who did not sign in stay on this device only.

The client signs in as a device of its user (F054, ADR-028). `src/lib/account.js` registers the browser at the server, sends the user to the consent page of the server, and changes the code that comes back into tokens. The account page of the server lists the device, and the user can end its connection there.
The sync runs in the worker (`src/lib/sync.js`). Its steps are those of the app and the command-line tool: `sync/src/proto.rs` has them with no network, and `core/src/sync.rs` of the web core puts them around the requests of the browser, so the worker answers the page during a sync.
A sync starts at the start of the client, one second after a change, when the live channel of the server says that a different device changed a note, and when the network comes back.
Attachments go to the server and come from it in parts of 4 MB. The sign-in of the device is a file on OPFS.
Shares and versions work as in the app (F057). The Share button over a note opens a dialog: the owner adds a user of the server by name as a reader or an editor, changes the role, and removes a member, and a member leaves a note of a different user. A note that a different user shares shows who shares it and the role of the user, in its row and over the note, and the editor cannot change a note that the user can only read. If the server refuses a change of a note, because the role of the user changed before the device heard of it, the client takes the change back and says so.
The History button lists the versions of the note on the server with the time, the author, and what changed. The user reads a version, compares it with the note now, restores it, and saves the note as a version.
An attachment of more than 16 MB does not come with a sync, and comes when its note opens.
The foot of the sidebar shows the account and where the notes are: on the server, on the way, or on this device only because there is no connection or the storage is full.

## Build

You need these tools:

- Node.js with npm
- clang
- Rust through rustup, with the target `wasm32-unknown-unknown` and the component `llvm-tools`

`build.sh` installs `wasm-bindgen-cli` into `core/target/tools`, builds the core, installs the npm packages if `node_modules/` is missing, and builds the page with Vite.
The build ends with `scripts/finish.mjs`. It writes `dist/sw.js` with the list of the files, and a Brotli copy of each file that gets smaller.

`server/build.rs` puts each file of `dist/` into the binary of `chaoz-server`.
So `cargo build -p chaoz-server` has the client only if `build.sh` ran before.
With no `dist/`, the server builds with no client and answers 503 under `/app`.
The variable `CHAOZ_WEB_CLIENT=required` makes that an error. `server/Containerfile` sets it.
The client is 7.62 MB as files and 2.01 MB with Brotli.

## Test

`test.sh` needs what `build.sh` needs, Google Chrome, and the browsers of Playwright:

    npx playwright install firefox webkit

`test.sh` builds the server and the command-line tool and runs `test/sync.mjs`: a server with a new data directory, a browser that signs in, and the command-line tool as a second device.
`test.sh` also runs the tests of the styler, of the gate, and of the model of the outline, the tests in the browsers (`test/e2e.mjs`), and the benchmarks of principle 1.
`test/bench-editor.mjs` opens a note of 100,000 words at its start and in the middle, and types in a paragraph of 2,000 words.
`test/bench-outline.mjs` opens an outline of 10,000 items and gives each structure command with a real key: indent, outdent, move, add, remove, split, merge, an arrow to the next row, collapse to depth 1, expand all, and a selection of all rows.
A budget that breaks fails the tests.
On the reference Mac the outline opens in 34 ms in Chrome, 42 ms in Firefox, and 35 ms in WebKit (budget 50 ms), and each command with its layout takes at most 7 ms at p99 (budget 16 ms).
`test.sh --bench` also needs the generated store from `cargo run --release -p chaoz-bench`.
One benchmark is just over its budget in Firefox: the save in a note of 100,000 words takes 10.6 ms at p99, and the budget is 10 ms. Chrome takes 5.5 ms and WebKit 3.9 ms (ADR-037).
`server/tests/client.rs` tests the routes of the server.

## Files

| Path | Content |
|---|---|
| `build.sh` | The build of the client |
| `test.sh` | The build and the tests |
| `core/` | The crate `chaoz-web-core`: the core as WebAssembly. The feature `bench` adds the benchmarks |
| `src/` | The pages in Svelte, the worker `worker.js`, and the service worker `sw.js` |
| `src/lib/` | The code of the page thread that calls the worker, and the preview of a note |
| `public/` | The manifest and the icons |
| `scripts/` | `finish.mjs` ends the build. `icons.mjs` draws the PNG icons from `public/icon.svg` |
| `test/` | `e2e.mjs` is the test in the browsers, `bench-editor.mjs` and `bench-outline.mjs` the benchmarks, and `sync.mjs` the test with a server. `serve.mjs` is the server for the tests. `screenshots.mjs` takes the pictures of the README (`scripts/screenshots.sh`) |
| `dist/` | The output of the build, not in git |

## Caveats

- The sign-in in an installed app is not tested. The manifest has the scope of the whole server, so that the pages of the sign-in stay in the window of the app.

- A call that changes the store can fail in a tab that does not own the store, if the owner closes at that moment. The client does not send such a call again, because the owner may have done it.
- In Safari and in Chrome, a page in a tab gets no persistent storage, so the client shows only the page that tells the user to install it. The tests give the answer of the browser themselves (`test/e2e.mjs`).
- An installed app in Safari runs with no persistent storage. The client trusts the rule of Safari that it keeps the data of an installed web app (ADR-036).
- The installed app is not measured yet in Chrome, in Edge, on Android, and on iOS (F049).
- Undo takes back the structure commands, the task states, delete, duplicate, and paste. It does not take back a split, a merge, or the text of an edit that ended.
- A row of the outline that is not in the edit shows no table as a table and no image of an attachment.
- A second tab that shows the same note gets the text of the first tab after each change. Two tabs that type in the same note at the same moment can lose keys of one of them.

## See also

`docs/server.md`, `docs/principles.md`, `web/spike/README.md`, ADR-020, ADR-023, ADR-034, ADR-036, ADR-038
