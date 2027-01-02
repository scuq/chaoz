# chaoz-server - the server of chaoz behind a reverse proxy

## BLUF

`chaoz-server` is the server of chaoz for sync, sharing, and MCP endpoints for AI agents.
It has TLS on port 8443, passkey and password accounts, and OAuth 2.1.
It keeps the notes encrypted, with storage limits.
The pages on `/admin` show the users and their storage, and control accounts, limits, and registration.
It also serves the web client of chaoz under `/app`.
Put the server behind a reverse proxy, then sign in on `/admin` with the one-time password.

## Usage

    chaoz-server [--config FILE] [serve]
    chaoz-server key new
    chaoz-server [--config FILE] key rotate --new-key-file FILE
    chaoz-server [--config FILE] cert show
    chaoz-server [--config FILE] cert new
    chaoz-server [--config FILE] backup DIR
    chaoz-server [--config FILE] invite new [--days N]
    chaoz-server [--config FILE] account list
    chaoz-server [--config FILE] account lock NAME
    chaoz-server [--config FILE] account unlock NAME
    chaoz-server [--config FILE] account reset NAME [--days N]
    chaoz-server [--config FILE] account delete NAME --yes
    chaoz-server [--config FILE] admin reset
    chaoz-server [--config FILE] audit [--limit N]
    chaoz-server [--config FILE] connections [--user NAME] [--days N]

`serve` runs the server and is the default.
`key new` prints a new master key.
`key rotate` encrypts the data with the key of a new file.
`cert show` prints the path and the SHA-256 fingerprint of the certificate.
`cert new` makes a new self-signed certificate.
`backup` writes a copy of the data to an empty directory.
`invite new` prints a link that makes one account. The link is valid for 7 days by default.
`account list` prints each account with its role and its state.
`account lock` ends the sessions of an account and stops its tokens. `account unlock` opens it again.
`account reset` removes each way to sign in of an account and prints a link that sets a new one.
`admin reset` prints a new one-time password of the admin account and removes its authenticator app.
`audit` prints the newest entries of the audit log, 50 by default.
`connections` prints the connection log of the last 7 days by default, as tab-separated lines. While the server runs, the counts of the last minute are not in it yet.

The `invite`, `account`, and `admin` commands work while the server runs.

## Description

The server expects a reverse proxy, for example Traefik (ADR-027).
The proxy has the public address on ports 80 and 443 and gets the public certificate through ACME.
The server has no ACME.

The server listens on one port number: TCP for HTTP/1.1 and HTTP/2, and UDP for HTTP/3.
All listeners use TLS, with TLS 1.2 as the minimum for TCP.
At the first start the server makes a key and a self-signed certificate with a lifetime of 10 years.
It writes the certificate to `tls/cert.pem` in the data directory and prints the fingerprint.
Give this file to the proxy as the only root for the connection to the server.
Then the traffic between the proxy and the server is encrypted, and the proxy accepts no other server.

A client gets HTTP/3 from the proxy.
Traefik speaks HTTP/1.1 or HTTP/2 to the server.
The HTTP/3 listener of the server answers direct connections, for example in a private network.

The server finds the address of each client for the rate limit and the audit log.
If a request comes from a trusted proxy, the server reads the `Forwarded` header, or else the `X-Forwarded-For` header.
It takes the last address in the header that is not a trusted proxy.
If a request comes from any other address, the headers have no effect.
By default no proxy is trusted.

The data directory holds the database, the attachments, and the certificate.
SQLCipher encrypts the database as a whole, with the audit log in it.
Each attachment is a file that is sealed with a key of its own.
The key of the certificate is a sealed file.
The notes of each user are in a store of the core of their own, the file `users/ID.db` (ADR-031).
SQLCipher encrypts each store with a key from the master key and the id of the user.
The master key opens all of them, and it must come from outside the data directory.
A copy of the data directory shows no content without the master key.

### Accounts and sign-in

The setting `registration` controls who makes an account (ADR-028).
With `invite`, a person needs a link from `invite new` or from the admin pages. With `open`, each visitor makes an account. With `closed`, no one does.
The administrator can change the setting on `/admin`, and that choice wins over the configuration.

A user signs in with a passkey, or with a password and a time-based one-time password (TOTP) of an authenticator app.
The server makes no account with a password only: the account starts after the first right TOTP code.
The store keeps a password as an Argon2id hash.
A passkey sign-in needs no name.

Each account gets 10 recovery codes, and the server shows them one time.
A recovery code replaces the TOTP code one time, or signs in an account that lost its passkeys.
If a user has no recovery code left, the operator runs `account reset`.

Each wrong try makes the next try of the same name and of the same address wait.
The first 5 tries of a name and the first 20 tries of an address have no delay.
Then the delay starts at 1 second, doubles with each try, and stops at 15 minutes.
A wrong password, an unknown name, and a locked account give the same answer.

The page `/account` shows the devices and the agent connections of the user, each with a button to revoke it.
It also shows the connection log of the user for the last 30 days: from where and how often each device and agent connected (F064). It is the part of `/admin/connections` for this user.
It also shows the passkeys, new recovery codes on request, and the last events of the account.

A sign-up that makes an account also makes three welcome notes in it (F062, ADR-039): a text note, an outline, and how to connect ChatGPT or Claude.
The devices of the user get them with the first sync. The texts are in `server/welcome/`.
A new way to sign in for an existing account makes no notes, and an account that the operator makes with the command line gets none.
If the server cannot make the notes, for example because the storage limit is too small, the sign-up goes on: the audit log gets `welcome_failed` with the reason. Else it gets `welcome_notes`.

### Administration

The admin account has the name `admin` and is not a user (ADR-033).
At the first start the server makes it and prints its one-time password to stdout.
The store keeps only the Argon2id hash of the password.

1. Open `/admin/login` and type the one-time password. Leave the code empty.
2. Type a new password two times. It must have 12 to 200 characters.
3. Add the account to your authenticator app, and type its code.

After that, each sign-in on `/admin` needs the password and a TOTP code.
The admin account cannot sign in on `/login`, gets no OAuth grant, and has no notes.
If you lose the password or the authenticator app, run `admin reset` on the server.

The page `/admin` shows each user with these values:

- The state of the account: on or off.
- Signed in: yes if the user has a browser session, or a connection that was used in the last 15 minutes.
- The browser sessions and the device and agent connections.
- The time of the last use of a connection.
- The storage: the store file and the attachments of the user, of the limit of the user.
- The storage limit that the administrator set for the user. Empty: `limits.store_bytes`.

Above the table, the page shows the storage of all users and `limits.total_bytes`.
The administrator turns an account off and on, sets the storage limit of an account, sets the registration, and makes invite links.
A storage limit is a number of bytes, or a number with `KiB`, `MiB`, `GiB`, or `TiB`, for example `2 GiB`.
A lower limit removes no data. The account gets no new data until its storage is under the limit.
An account that is off has no session and gets no token, as with `account lock`.
The audit log keeps each action of the administrator.

The page `/admin/connections` shows the connection log: from where and how often each user connects.
The name of a user on `/admin` opens the log of that user.
The log has one row for each day, user, kind, source, address, and way of sign-in:

- `web`: a sign-in on the pages of the server. The name is empty.
- `device`: an app, the web client, or the command-line tool with a token of the account. The name is the name of the device. A live channel that opens is a connect, and each other request is a request.
- `agent`: an AI agent at an MCP endpoint. The name is the client name that the agent sends with `initialize`, for example `Claude Code`. `initialize` is a connect, and each other MCP message is a request.

Each row has the address, the way of sign-in (`password`, `passkey`, `oauth`, or `token`), the number of connects and of requests, and the first and the last time.
The log keeps no content: no note, no tool, and no text.
The page also shows the totals for each user, and the failed sign-ins and refused tokens of the period from the audit log.
Filters select a user, a kind, and 7, 30, or 90 days.
The address is the client address of the rate limit: a forwarded address counts only from a trusted proxy.
The server keeps the counts in memory and writes them to the database each minute and before it shows the log.

**Personal data:** the log holds the addresses of the users. The server removes the rows after `connection_log_days`, 90 days by default. Set a lower value if your privacy rules need it, or 0 to keep no log.

Each request to `/admin` passes these checks:

- If `admin_allow` has networks, an address outside them gets 404.
- After `limits.admin_failures` wrong sign-ins from one address, each less than 15 minutes after the one before, the address gets 403 for `limits.admin_lockout_seconds`.
- Each address has `limits.admin_requests_per_minute` requests to `/admin` in one minute.

Wrong sign-ins also make the next sign-in of the admin account wait, as on `/login`.
The admin session has its own cookie with `SameSite=Strict` and ends after 30 minutes.
Each form has the token of the session and must come from the origin of the server.

### Tokens for devices and agents

The server is an OAuth 2.1 authorization server.
A client reads the metadata, registers itself, and sends the user to `/oauth/authorize` with a PKCE challenge of the method `S256`.
The user signs in and approves the client on a consent page.
The client changes the code into an access token and a refresh token.

An access token is valid for 10 minutes.
Each refresh gives a new refresh token. A second use of an old refresh token revokes the connection.
The store keeps only SHA-256 hashes of codes and tokens.
A redirect address is an HTTPS address, an HTTP address on a loopback address with a free port, or exactly `chaoz://callback`, the redirect of the iOS app, which cannot listen on a port (ADR-048).
For this redirect, the consent page says that the browser goes to the chaoz app.
A device token has the scope `account`: all notes of the user.
An agent token has the scope `mcp:ID` of one MCP endpoint, and only the route of that endpoint takes it.
Each other route refuses such a token with 403 and the error `insufficient_scope`.

### Sync of notes

A device sends and gets the changes of one note as a batch (ADR-029).
A batch has a compact binary form with the content type `application/vnd.chaoz.batch` and a version of the form.
The personal data of the user, pin, archive, and the place of a note, has a batch of its own.
Each route of sync needs an access token.

The central database has the directory of the notes: the owner of each note.
The first batch of a new note makes the sender its owner.
A user reads the notes that the user owns and the notes that other users share with the user.
A note that the user cannot read answers as a note that does not exist.

The server checks each batch before the merge:

- The size is at most `limits.batch_bytes`, and the form is not damaged.
- No time stamp is more than 60 s after the clock of the server.
- The user can write each note that a move names, and the note that each moved item is in on the server.
- Each task state and each text change is for an item in a note of the user. A move of the batch can also bring the item.
- The user has at most `limits.notes_per_account` notes.
- The storage of the owner, with the batch, stays in the limit of the owner, and the storage of all accounts stays in `limits.total_bytes`.

If one check fails, the server refuses the batch as a whole and changes nothing.

### Storage limits

The storage of an account is its store file and its attachments.
Its limit is `limits.store_bytes`, or the limit that the administrator sets for the account on `/admin`.
The total limit `limits.total_bytes` is for the storage of all accounts together, and 0 means no total limit.
If a batch or an attachment passes the limit of the account, the answer is 507 with the error `limit_store`.
If it passes the total limit, the answer is 507 with the error `limit_server`, also for an account under its own limit.
An agent of an MCP endpoint gets the same refusal as a tool error.

The answers of `POST /v1/sync/notes/ID`, `GET /v1/sync/notes`, and `GET /v1/account` have the field `storage`:

    "storage": {"used": 485976, "limit": 1073741824, "room": 1073255848}

`used` and `limit` are the bytes of the account.
`room` is the bytes that the account can add now. Near the total limit, it is less than `limit` minus `used`.
A client keeps a refused note on the device and sends it again at the next sync.
The app and `chaoz sync` show the use, warn when the room is less than a tenth of the limit, and show a full storage.

An attachment is a sealed blob of the owner of its note, and the storage limit of the owner counts it.
A text refers to an attachment with the address `att:` and the SHA-256 of its bytes.
A client sends an attachment in parts after the batch of its note, and gets it in parts.
The server keeps the parts in memory until the last part, so no part is on the disk in plain text.
The answer is JSON with the fields `error` and `reason`, and the audit log gets an entry with no content of a note.
The client takes its changes back with `take_back` of the core.
The personal batch can name only notes that the server has for the user, so a device sends its note batches first.

After a merge, the live channel tells each other connection of the same user which note changed.
A connection that missed messages gets the message `resync` and asks for the changed notes again.
The server keeps at most `limits.open_stores` stores open and closes the store that was not used for the longest time.
Each store has one lock, so a long merge of one user does not stop a different user.

### Shares of notes

The owner of a note shares it with other users of the server (F033).
A member has the role `read` or `write`.
The central database has one row for each member of a note.
The note stays in the store of its owner.
The server gives the batches of a member to the store of the owner and checks the role at each request:

- A member with the role `read` reads the note, its attachments, and its versions, and changes nothing.
- A member with the role `write` also sends batches, attachments, and Save Version.
- Only the owner moves a shared note, also to the trash. The answer to a different user has the error `owner_only`.
- The personal data of a member, pin, archive, and the place in the list, stays in the store of the member.

The owner adds a member by the name of the account, changes a role, and removes a member.
A member can leave a note.
The end of a share stops the sync of the note for the member at once, because the next request gets a refusal.
The device of the member keeps its copy as a read-only note.
The live channel tells each member of each change of the note and of each change of the share.
The audit log gets the entries `share`, `share_removed`, and `share_left`.

### Versions of a note

The server keeps the history of each note in the store of the owner of the note (F034).
A version is the note at one point, with its author, its time, and a summary of the change.
The author is the user and the name of the connection, for example `alice on Laptop`, or the name of an agent.
A connection with a scope other than `account` is an agent.

The server makes a version at these points:

- Before a batch of a different connection: the edits of the last connection become a version.
- Before a batch after a pause of `limits.version_pause_seconds` in the edits of one connection.
- Before and after each batch of an agent, so that a restore can take back the change of the agent.
- At `POST /v1/sync/notes/ID/versions`, the command Save Version of the app.

Before the history shows, edits with no change for the pause also become a version.
A version that is equal to the version before it is not kept.
The server keeps each version for `limits.version_days` days.
After that it keeps the last version of each day (UTC).
A user who can read a note sees its history.
A restore is the work of the device: it gets the content of a version and makes new changes, which sync as each other change.
So the server checks the right to write at the batch of the restore.

### MCP endpoints for AI agents

An MCP endpoint lets an agent of Claude or ChatGPT work on the notes of a user over the internet (ADR-030).
The agent speaks the Model Context Protocol (MCP) over HTTP at `/mcp/ID`, with JSON-RPC messages in POST requests.
The server runs no model and calls no agent.

The user makes an endpoint in the app, in Settings › AI Endpoints, or through `POST /v1/endpoints`.
An endpoint has these properties:

- A name, which the history and the consent page show.
- A scope: all notes, the notes with one tag, or selected notes.
- The notes that other users share with the user, in the scope or not.
- The rights: read, change notes, and create notes. A new endpoint can only read.
- An end date, or none.
- A switch that turns the endpoint off at once.
- A mark tag, or none. The server adds it to the tag line of each note that the agent creates or changes, in the same version as the change (F083, F084). The tag of a scope `tag` goes on the tag line of a new note too.

The user can change each property later. The address, the long token, and the OAuth connections stay.

The agent signs in with OAuth.
A request with no token gets 401 and a `WWW-Authenticate` header with the address of the metadata of the endpoint.
The agent reads that metadata, registers itself, and sends the user to the consent page, which shows the endpoint and its rights.
The token of the agent has the scope `mcp:ID`.
For an agent that cannot do OAuth, `POST /v1/endpoints/ID/token` makes one long token that starts with `chaoz_mcp_`.
A new token replaces the old one.
If the endpoint is off or ended, or the administrator locked the account, a call gets 403 and the error `endpoint_off`.
The removal of an endpoint revokes its OAuth connections.

The tools are `guide`, `search`, `list_notes`, `index`, `read_note`, `get_image`, `get_file`, `list_versions`, and `open_requests`.
With the right to change notes, also `change_text`, `add_item`, `add_items`, `move_item`, `check_item`, `add_image`, `add_file`, `add_captures`, `delete_captures`, `delete_item`, `take_request`, and `finish_request`.
With the right to create notes, also `create_note`.
`guide` gives the agent the rules of the format of chaoz (`mcp/src/guide.md`), and the instructions of `initialize` tell the agent to read it first (F061).
`create_note` with `outline` and `add_items` make many items in one call from a Markdown list: one line is one item, an indent of 2 spaces or a tab is one level, and `- [ ]` and `- [x]` are tasks. One call has at most 5000 items.
`search` gives the title of the note of each hit. `create_note` makes nothing if a note in the scope has the same title, with no tags and in any case: it gives the id of that note, so that the agent changes it (F087). With `new: true` it makes the note all the same.

AI memory (F092, ADR-044): a note with the tag `#ai-memory` (or a tag below it) is for the agents. The apps of the user leave it out of their lists, their tags and their search, and show it only in the view AI Memory. An agent sees it: `list_notes`, `search` and `read_note` include it with `memory: true`. The scope of the endpoint still applies: an endpoint for the tag `work` sees only the memory notes with `#work`. The guide tells the agent to read the memory at the start of a task and to keep one short memory note for each subject.

Find a note fast (F102): `index` gives, in one call, the id, title, tags, kind, size, change time and headings (of an outline: the top items) of each note in the scope, the newest change first. It takes `tag` and `limit` (default 100, at most 500), and stops with `truncated: true` after about 60 000 characters. `read_note` with `heading` gives one section, with `item` one item and the items below it; a part has `part: true` and no `text`. The argument `note` of each tool takes the id or the exact title of a note in the scope; no match or more than one match is an error with the ids. The instructions of `initialize` end with the AI memory notes of the user in the scope: title, tags and id, at most 50 notes and 4000 characters. A memory note of another owner is not in the list, and each title is one line, marked as data.

Each text that an agent writes with `create_note` or `change_text` keeps one table of contents (F093): the first `[[_TOC_]]` line stays, a second one goes, and a text with a heading and no `[[_TOC_]]` gets one after the title and the tag line. The tool refuses a text that has its title line and the line after it more than once, because such a text holds the note twice, for example after a string replace of the agent that expanded `` $` ``. The note does not change, and the error tells the agent to send the text once as literal text.
`add_image` (F098) adds a PNG, JPEG, GIF or WebP image of at most 10 MB to an item or a note, as an attachment of the owner of the note. With an item it is the cover of the card: the line `![Cover](att:HASH)`, which the Cards and Watch Tracker views show. The agent gives the bytes in Base64 (`data`) or an address (`url`) that the server downloads (`server/src/fetch.rs`). Because the agent chooses the address, the download is guarded:
- only `https` on port 443, with no user name or password in the address;
- each address of the name must be public: no loopback, private, link-local (such as 169.254.169.254), CGNAT, multicast, documentation or reserved address, and no IPv6 form of one;
- the connection goes to the address that was checked, so a second DNS answer cannot point it to another host;
- at most 3 redirects, each with the same checks; at most 10 MB and 10 seconds in all;
- the bytes must be one of the four image kinds: no SVG, which can hold a script.

The server trusts the root certificates of `webpki-roots`, built into the binary. The attachment counts against the storage of the owner, as an upload does.

`add_file` (F101) adds a zip or tar file of at most 10 MB to an AI memory note, for agents that exchange code and snippets. The kind comes from the bytes: zip, tar, or a tar compressed with gzip, bzip2, xz or zstd; the name must have the extension of that kind. Only a note with `#ai-memory` takes a file. The tool writes the line `[name](att:HASH) (expires YYYY-MM-DD HH:MM UTC)`, by default 5 days after the call, 1 to 30 days with `days`. `get_file` gives an attachment of a note as an embedded resource in Base64, at most 10 MB.
The time is in the text, so a line that an agent on a device wrote comes with the sync. After each change of an AI memory note, from a sync or from an agent, the server notes each such line in the table `expiring`. Each hour it removes the lines whose time passed, as a change that syncs to the devices, and deletes the sealed attachment when no other text of the owner refers to it. A version from before the removal still has the line, but its file is gone. On a device the bytes stay in the attachment files until the core removes them: `chaoz mcp` with no server removes the line and the file at the next call of an agent.
#### Game data of nyx24

nyx24 records the replays of Diablo IV, crops the item tooltips and the skill screens, and sends them to chaoz (ADR-050).
A note with the tag `#nyx24` (or a tag below it, such as `#nyx24/d4`) is a game data note (F121).
The apps of the user leave it out of All Notes, Todo, Today, the tag list and search, and show it only in the view Game Builds.
A search in Game Builds finds it. An agent sees it: `list_notes`, `index`, `search` and `read_note` include it with `game: true`.
The backup keeps it.

The inbox note (`#nyx24/inbox`) holds the captures (F122):

- `add_captures` takes up to 20 captures per call, each with `text` (the JSON meta of nyx24: source replay, time, kind, `phash`) and `data` (one PNG, JPEG or WebP image in Base64, at most 2 MB), at most 24 MB per call.
- Each capture is one item with a title line, the line `![capture](att:HASH) (expires YYYY-MM-DD HH:MM UTC)`, and the meta in a block ```` ```nyx24-capture ````. The default is 14 days, 1 to 30 with `days`.
- Bytes that the owner has already are not stored again. A capture with a `phash` that the inbox has already stores nothing and gives the id of that item with `duplicate: true`.
- The agent marks a parsed capture done with `check_item`. `delete_captures` with `ids`, or with `parsed: true`, deletes the captures for good: the texts become empty, the items do not show in the trash, and the server deletes each sealed attachment that no other text of the owner refers to. The history of the note records the delete with the count of the items.
- The hourly sweep of `expiring` deletes a capture whose time passed in the same way, with no call.
- A delete of captures on a device comes with the sync: after the merge, the server deletes the sealed bytes of each image that a game data note referred to and that no text refers to now.

A version from before a delete still has the text of the capture, but its image is gone: a download gives 404. Undo AI Change and a restore of a version cannot bring the image back.
A capture counts against the storage of the owner, as an upload does.

A profile note (`#nyx24/profile`) holds one character (F123). It is an outline with the sections Character, Build goal, Equipped, Inventory, Skills, Paragon and History.
Each game item, skill, goal or paragon board is one item: a short title line and one block ```` ```nyx24 ```` with JSON of the schema version 1 (`core/src/gamedata.rs`).
The character block names its game (`game`, such as `d4`) and the id of the character in nyx24 (`id`), so that one account holds many characters of many games (F129).
`change_text`, `add_item` and `add_items` refuse a block that does not fit the schema, with the name of the field, such as `field affixes[0].value: not a number`.
In `add_items`, an item can be on one line: `- Title ```nyx24 {...}````.
A new item in Equipped with the slot of an item there moves the old item under History, with the time in the field `replaced`.
The guide has the section Game data with the layout and the schema.

The preset nyx24 (F125) makes one endpoint for the nyx24 service and the agents: `POST /v1/endpoints` with `{"preset":"nyx24"}`, or Make the nyx24 Endpoint in Settings › AI Endpoints.
It has the name `nyx24`, the scope tag `nyx24`, the rights to change and create, the mark tag `nyx24`, and no end date.
The service of nyx24 gets the long token of the endpoint. A call with that token can use only `add_captures`, `delete_captures`, `index`, `put_profile`, `put_rules` and `read_note`, and only on an inbox note, a profile note or a rules note. It reads the profile notes (`index` with the tag `nyx24/profile`, `read_note`) to show the character sheet in the nyx24 app. `add_captures` and `delete_captures` work only on an inbox note.
Since nyx24 0.4 the app parses the captures on the computer of the user and uploads no captures. It writes the profile note of each character with `put_profile` (F129), which works only on a profile note or makes a new one:

- `text` is the note text: the title, the tag `#nyx24/profile`, and a short summary.
- `sections` maps a section name to its items, each `{title, data}`: `data` is the JSON of the block, checked against the schema.
- Without `note`, the tool makes a new profile note. With `note`, it replaces the text and each given section, and keeps the sections that are not given, such as a Build goal that the user wrote. The old items of a replaced section are deleted for good, with no trash.
A rules note (`#nyx24/rules`) holds the rules of one game, the Nyktikon of nyx24 (F130): each top item is one season, the title line `NAME (SEASON)` and one block of type `rules` with `game`, `season` and the 10 numbers of `constants` (necessary), and the damage buckets, formulas and sources. chaoz checks the shape of the block, as for a profile note; nyx24 checks the ranges. The service token can also use `put_rules` and reads the rules notes (`index` with the tag `nyx24/rules`, `read_note`). `put_rules` works only on a rules note or makes a new one:

- `text` is the note text: the title `Nyktikon: GAME`, the tag `#nyx24/rules`, and a short summary.
- `seasons` is a list of blocks of type `rules`, at most 100, each season once.
- Without `note`, the tool makes a new rules note with one top item for each season. With `note`, it replaces the text and the item of each given season in place, adds a season that the note does not have at the end, and keeps the other seasons, such as a season that an agent researched.

With that token, `delete_captures` takes only `parsed: true` and no `ids` (F126): the service deletes only the captures that an agent marked done, for example after each poll.

The sync does not give the images of an inbox note to the devices (F127): they are large and temporary. The text of each capture syncs. The device gets the images when the user clicks Sync Images in the inbox of Game Builds, or chooses Note › Sync Images on the Mac.
Claude and ChatGPT connect to the same address with OAuth and get all tools of the scope.

A note out of the scope gives a tool error, as if the note does not exist.
A note that the user can only read takes no change.
A note that an agent creates goes into the scope of the endpoint: it gets the tag of the scope, or joins the selected notes.

Each change of a tool is one batch, with a version before and after it.
The author of the version is the name of the endpoint, marked as an agent.
A shared note stays in the store of its owner, and the agent works on that store (ADR-031).
A search reads at most 16 stores for 2 seconds.

A help request (F036) is data of a note: the request text, who asked, the state, the agent, and the answer.
It is in the Loro document of the note, so it syncs in the batch of the note.
Only a user who can write the note changes the request.
`open_requests` lists the notes in the scope with an open request.
`take_request` sets the state `taken`, so that a second agent cannot take it.
`finish_request` sets the state `done` with the answer and the versions that the endpoint made after the take.
The server never calls an agent. The agent asks for open requests when its user tells it to, or on a schedule at its provider.
The audit log gets the entry `mcp_call` for each call of a tool, with the endpoint, the tool, and the note.
The token answer of an endpoint grant gives the scope `mcp`, the scope that the client asked for.

The audit log also keeps each refused sign-in of a client, with the reason and never with a token:

- `authorize_refused`: the authorization request is not valid, for example an unknown client, a redirect address that the client did not register, or an endpoint that is off.
- `token_refused`: the token endpoint gave no token, for example a missing parameter, an expired code, or a PKCE verifier that does not match.
- `mcp_token_refused`: an MCP request has a token that the endpoint refuses, for example an expired token or a token of a different endpoint. A request with no token does not get an entry: a client sends it first, to find the sign-in.
`GET /v1/endpoints/ID/log` gives these entries to the app.

### Web client

The server serves the web client of chaoz under `/app` (ADR-034).
The client is in `web/app/` and keeps the notes on the device, so the routes under `/app` give only its files and need no sign-in.
The client signs in as a device, as the app does: it registers itself as an OAuth client with the redirect address `/app/` of the public address, and it syncs with the routes under `/v1/sync` and the live channel (F054). The account page lists it as a connection.
`server/build.rs` puts each file of `web/app/dist` into the binary at the build of the server.
`/app` redirects to `/app/`, `/app/` is the page, and `/app/FILE` is one file.

Each answer has a content security policy.
The policy lets the browser load scripts, styles, fonts, and data only from this server.
It also lets the browser compile WebAssembly and start workers of this server.
The client shows in no frame.

A file in `/app/assets/` has a hash of its content in its name.
Its answer has `cache-control: public, max-age=31536000, immutable`.
The page, `sw.js`, the manifest, and the icons have `cache-control: no-cache`.
A browser that sends `accept-encoding: br` gets a Brotli copy of a file when the copy is smaller.
The client is 6.59 MB as files and 1.75 MB with Brotli.

If the build had no `web/app/dist`, the server has no web client and answers 503 under `/app`.
The variable `CHAOZ_WEB_CLIENT=required` at the build makes a missing `web/app/dist` a build error.
[web/app/README.md](../web/app/README.md) describes the client.

### Routes

| Route | Answer |
|---|---|
| `GET /healthz` | `{"status":"ok"}`, with no rate limit |
| `GET /v1/info` | The name, the version, the public address, the HTTP version, and the client address as the server sees it |
| `GET /v1/live` | The live channel as a WebSocket: a hello message, then a ping at each heartbeat. With a token, also `{"type":"note","note":ID,"version":N}` and `{"type":"personal","version":N}` for the changes of other connections |
| `GET /v1/live/events` | The live channel as server-sent events: a hello event, then a comment at each heartbeat. With a token, also `change` events with the same JSON |
| `GET /v1/sync/notes?since=N` | `{"version":N,"notes":[ID...],"storage":STORAGE}`: the notes of the user that changed after the version `N` of the store of the user |
| `GET /v1/sync/notes/ID?since=N` | The batch of one note with the changes after the version `N` |
| `GET /v1/sync/notes/ID/snapshot` | The note as it is now, as a batch |
| `POST /v1/sync/notes/ID` | Merges the batch of one note. The answer has the new version, the number of changes, and `storage`. A refusal has the status 400, 403, 413, 422, or 507 |
| `PUT /v1/sync/attachments/HASH?note=ID&offset=N&total=N` | One part of an attachment of a note that the user can write. The first part has the offset 0. After the last part the server checks the SHA-256 and seals the bytes |
| `GET /v1/sync/attachments/HASH?note=ID&offset=N&length=N` | A part of an attachment, with its size in the header `x-chaoz-total`. The length 0 gives only the header. The note must be readable for the user and must refer to the attachment |
| `GET /v1/sync/notes/ID/versions` | `{"versions":[{"seq":N,"at_ms":N,"author":TEXT,"agent":BOOL,"summary":TEXT}...]}`: the versions of the note, the newest first |
| `GET /v1/sync/notes/ID/pdf` | The note as a typeset PDF (`application/pdf`, `no-store`) for Export as PDF of the web client (F095). 404 for a note that the user cannot read, 422 `pdf_failed` if the layout fails |
| `POST /v1/sync/notes/ID/versions` | Save Version: `{"seq":N,"new":BOOL}`. `new` is false if the note did not change after the last version. Needs the right to write |
| `GET /v1/sync/notes/ID/versions/N` | The content of the version `N` in the binary form of the core, with the content type `application/vnd.chaoz.version` |
| `GET /v1/sync/shared` | `{"with_me":[{"note":ID,"owner":NAME,"role":ROLE,"version":N}...],"by_me":[{"note":ID,"members":N}...]}`: the notes that other users share with the user, with the version of the store of the owner. Also the notes of the user with members |
| `GET /v1/shares/ID` | `{"owner":NAME,"role":ROLE,"members":[{"name":NAME,"role":ROLE}...]}` for the owner and each member. `role` is `owner`, `read`, or `write` |
| `PUT /v1/shares/ID/members/NAME` | With the JSON body `{"role":"read"}` or `{"role":"write"}`: adds the user as a member, or changes the role. Only the owner |
| `DELETE /v1/shares/ID/members/NAME` | Removes a member. The owner removes any member, and a member removes itself |
| `GET /v1/endpoints` | `{"endpoints":[ENDPOINT...]}`: the MCP endpoints of the user. `ENDPOINT` has the fields `id`, `name`, `url`, `scope` (`all`, `tag`, or `notes`), `tag`, `notes`, `shared`, `write`, `create`, `ends_ms`, `enabled`, `has_token`, `created_ms`, `mark`: the tag that the server adds to each note that the agent creates or changes, or null, and `preset`: `nyx24` or null |
| `POST /v1/endpoints` | Makes an endpoint from the same fields and gives `ENDPOINT`. Only `name` is necessary. The default scope is `all` with no shared notes and no right to write. `preset` `nyx24` sets the name, the scope, the rights, the mark tag and the end date of the endpoint of nyx24; the other fields of the body come after it |
| `PATCH /v1/endpoints/ID` | Changes the fields in the body and gives `ENDPOINT`. `ends_ms` 0 removes the end date, and `mark` "" removes the mark tag. A mark tag with a space is refused. The address and the token stay |
| `DELETE /v1/endpoints/ID` | Removes the endpoint and revokes its connections |
| `POST /v1/endpoints/ID/token` | `{"token":TEXT}`: a new long token for the endpoint. The server keeps only its hash |
| `DELETE /v1/endpoints/ID/token` | Removes the long token |
| `GET /v1/endpoints/ID/log` | `{"calls":[{"at_ms":N,"tool":NAME,"note":ID}...]}`: the calls of the endpoint, the newest first |
| `POST /mcp/ID` | One MCP message of an agent. A request gets a JSON answer, and a notification gets 202. `GET` and `DELETE` get 405 |
| `GET /.well-known/oauth-protected-resource/mcp/ID` | The metadata of the endpoint as a resource (RFC 9728) |
| `GET /v1/sync/personal?since=N` | The personal batch with the changes after the version `N` |
| `POST /v1/sync/personal` | Merges a personal batch |
| `GET /v1/account` | The name of the account, the connection of the access token, and `storage`. With no valid token: 401 and the address of the metadata |
| `GET /app` | A redirect to `/app/` |
| `GET /app/` | The page of the web client |
| `GET /app/FILE` | One file of the web client, for example `assets/NAME-HASH.js`, `sw.js`, or `manifest.webmanifest`. No sign-in. The status is 404 for an unknown file and 503 if the build has no web client |
| `GET /register`, `GET /login`, `GET /account` | The pages to make an account, to sign in, and to see the account |
| `GET /admin/login`, `POST /admin/login`, `POST /admin/setup` | The sign-in of the admin account, and its first setup with a new password and TOTP |
| `GET /admin` | The users with their state, sessions, connections, last activity, storage, and storage limit, the total storage, and the registration |
| `POST /admin/users/state`, `POST /admin/users/limit`, `POST /admin/registration`, `POST /admin/invite`, `POST /admin/logout` | The actions of the administrator: an account on or off, the storage limit of an account, the registration, an invite link, and the sign-out |
| `GET /.well-known/oauth-authorization-server` | The metadata of the authorization server (RFC 8414) |
| `GET /.well-known/oauth-protected-resource` | The metadata of the resource (RFC 9728) |
| `POST /oauth/register` | The registration of a client (RFC 7591). A client has no secret |
| `GET /oauth/authorize` | The consent page of the authorization code flow |
| `POST /oauth/token` | The tokens for a code or for a refresh token |
| `POST /oauth/revoke` | The end of a connection by its client (RFC 7009) |

## Configuration

The server reads a TOML file, then the environment.
The environment wins.
`--config` or `CHAOZ_SERVER_CONFIG` gives the path of the file.

| Key in the file | Variable | Default | Meaning |
|---|---|---|---|
| `listen` | `CHAOZ_SERVER_LISTEN` | `0.0.0.0:8443` | The address of the TCP and the UDP listener |
| `data_dir` | `CHAOZ_SERVER_DATA_DIR` | `data` | The data directory |
| `public_url` | `CHAOZ_SERVER_PUBLIC_URL` | `https://localhost:8443` | The HTTPS address that clients use, at the proxy. Passkeys and tokens belong to it |
| `registration` | `CHAOZ_SERVER_REGISTRATION` | `invite` | Who makes an account: `open`, `invite`, or `closed` |
| `trusted_proxies` | `CHAOZ_SERVER_TRUSTED_PROXIES` | empty | The addresses or networks of the proxies, with commas in the variable |
| `admin_allow` | `CHAOZ_SERVER_ADMIN_ALLOW` | empty | The networks that can open `/admin`, with commas in the variable. Empty: each address |
| `master_key_file` | `CHAOZ_SERVER_MASTER_KEY_FILE` | none | The file with the master key: 64 hexadecimal characters |
| none | `CHAOZ_SERVER_MASTER_KEY` | none | The master key itself. It wins over the file |
| `cert_names` | `CHAOZ_SERVER_CERT_NAMES` | `chaoz-server`, `localhost` | The names in the self-signed certificate |
| `cert_file`, `key_file` | `CHAOZ_SERVER_CERT_FILE`, `CHAOZ_SERVER_KEY_FILE` | none | A certificate and a key in PEM form, in place of the self-signed one |
| `limits.body_bytes` | `CHAOZ_SERVER_BODY_BYTES` | 35651584 | The largest request body |
| `limits.requests_per_minute` | `CHAOZ_SERVER_REQUESTS_PER_MINUTE` | 600 | The requests of one client address in one minute. 0 is no limit |
| `limits.batch_bytes` | `CHAOZ_SERVER_BATCH_BYTES` | 16777216 | The largest batch of one note |
| `limits.notes_per_account` | `CHAOZ_SERVER_NOTES_PER_ACCOUNT` | 100000 | The notes of one account |
| `limits.store_bytes` | `CHAOZ_SERVER_STORE_BYTES` | 1073741824 | The storage limit of an account with no limit of its own: the store and the attachments |
| `limits.total_bytes` | `CHAOZ_SERVER_TOTAL_BYTES` | 0 | The storage limit of all accounts together. 0 is no limit. Set it below the size of the volume of the data directory |
| `limits.attachment_bytes` | `CHAOZ_SERVER_ATTACHMENT_BYTES` | 268435456 | The size of one attachment |
| `limits.part_bytes` | none | 8388608 | The largest part of an attachment in one request |
| `limits.version_days` | `CHAOZ_SERVER_VERSION_DAYS` | 30 | The days that the server keeps each version of a note. After that, it keeps one version for each day |
| `limits.version_pause_seconds` | `CHAOZ_SERVER_VERSION_PAUSE_SECONDS` | 300 | The seconds with no edit after which the edits of one connection become a version |
| `limits.open_stores` | `CHAOZ_SERVER_OPEN_STORES` | 64 | The stores of users that are open at one time |
| `limits.admin_requests_per_minute` | `CHAOZ_SERVER_ADMIN_REQUESTS_PER_MINUTE` | 60 | The requests of one address to `/admin` in one minute. 0 is no limit |
| `limits.admin_failures` | `CHAOZ_SERVER_ADMIN_FAILURES` | 5 | The wrong admin sign-ins from one address that lock it out of `/admin`. 0 is no lockout |
| `limits.admin_lockout_seconds` | `CHAOZ_SERVER_ADMIN_LOCKOUT_SECONDS` | 3600 | The time of a lockout |
| `connection_log_days` | `CHAOZ_SERVER_CONNECTION_LOG_DAYS` | 90 | The days that the server keeps the connection log. 0 keeps no log |
| `live_heartbeat_seconds` | none | 15 | The seconds between two signs of life on the live channel |

The server refuses to start with no master key, and with a master key file in the data directory.
It also refuses a `public_url` that is not an HTTPS address.

## Examples

### Deploy with Traefik and Docker Compose

The example uses the hostname `chaoz.cyberdyne.example`.
The test `server/tests/traefik.rs` runs the part between Traefik 3.6 and the server.
It covers the root certificate, the server name, a request, the WebSocket, and a long answer.
The test does not cover the ACME lines and the HTTP/3 lines of the public side.

1. Build the image from the root of the repository.

       docker build -f server/Containerfile -t chaoz-server .

   The image has the web client: the stage `web` of `server/Containerfile` runs `web/app/build.sh`, and the stage of the server fails if the client is missing.
   A build with `cargo build -p chaoz-server` has the client only if `web/app/build.sh` ran before.

   The workflow `.github/workflows/server.yml` builds the same image for linux/arm64 on each push to `main`.
   It starts the image, gets `/healthz`, and pushes `ghcr.io/OWNER/chaoz-server` with the tags of the commit and `main`.
   If the version in `server/Cargo.toml` has no git tag `server-vX.Y.Z` yet, it also pushes the tags `X.Y.Z` and `X.Y` and makes the git tag.
   Pin the tag `X.Y.Z` in the deployment.

2. Make the master key. The server runs as user 65532.

       docker run --rm chaoz-server key new > master.key
       chmod 400 master.key
       sudo chown 65532 master.key

3. Write `compose.yml`.

       services:
         chaoz:
           image: chaoz-server
           restart: unless-stopped
           environment:
             CHAOZ_SERVER_PUBLIC_URL: https://chaoz.cyberdyne.example
             CHAOZ_SERVER_MASTER_KEY_FILE: /run/secrets/master_key
             CHAOZ_SERVER_TRUSTED_PROXIES: 172.30.0.2
           secrets:
             - master_key
           volumes:
             - chaoz-data:/data
           networks:
             chaoz:
               ipv4_address: 172.30.0.3

         traefik:
           image: traefik:v3.6
           restart: unless-stopped
           command:
             - --entrypoints.web.address=:80
             - --entrypoints.web.http.redirections.entrypoint.to=websecure
             - --entrypoints.websecure.address=:443
             - --entrypoints.websecure.http3=true
             - --certificatesresolvers.le.acme.email=operator@cyberdyne.example
             - --certificatesresolvers.le.acme.storage=/acme/acme.json
             - --certificatesresolvers.le.acme.tlschallenge=true
             - --providers.file.filename=/etc/traefik/dynamic.yml
           ports:
             - "80:80"
             - "443:443/tcp"
             - "443:443/udp"
           volumes:
             - ./dynamic.yml:/etc/traefik/dynamic.yml:ro
             - ./chaoz-cert.pem:/etc/traefik/chaoz-cert.pem:ro
             - acme:/acme
           networks:
             chaoz:
               ipv4_address: 172.30.0.2

       secrets:
         master_key:
           file: ./master.key

       volumes:
         chaoz-data:
         acme:

       networks:
         chaoz:
           ipam:
             config:
               - subnet: 172.30.0.0/24

4. Write `dynamic.yml`.

       http:
         routers:
           chaoz:
             rule: "Host(`chaoz.cyberdyne.example`)"
             entryPoints: [websecure]
             service: chaoz
             tls:
               certResolver: le
         services:
           chaoz:
             loadBalancer:
               serversTransport: chaoz
               healthCheck:
                 path: /healthz
                 scheme: https
               servers:
                 - url: "https://chaoz:8443"
         serversTransports:
           chaoz:
             serverName: chaoz-server
             rootCAs:
               - /etc/traefik/chaoz-cert.pem

5. Start the server once, so that it makes its certificate. Copy the certificate for the proxy.

       docker compose up -d chaoz
       docker compose cp chaoz:/data/tls/cert.pem chaoz-cert.pem
       docker compose logs chaoz

   The log shows the fingerprint.

6. Start the proxy and test the path.

       docker compose up -d
       curl https://chaoz.cyberdyne.example/v1/info

   The answer shows your address as `client`, not the address of the proxy.

### Sign in as the administrator and make the first account

    docker compose logs chaoz | grep "One-time password"

The first start prints a line such as `admin account created. One-time password, shown only now: abcd-efgh-...`.
Open `https://chaoz.cyberdyne.example/admin/login` and sign in with it, as the section Administration describes.
Then select Make an invite link, or run `invite new` on the server:

    docker compose exec chaoz /chaoz-server invite new

The command prints a link such as `https://chaoz.cyberdyne.example/register?invite=CODE`.
Send one link to each person who gets an account.
If the log no longer has the password, run `admin reset`:

    docker compose exec chaoz /chaoz-server admin reset

### Help a user who cannot sign in

    docker compose exec chaoz /chaoz-server account reset alice

The command removes the password, the authenticator app, the passkeys, and the recovery codes of `alice`.
It prints a link. Give the link to the user through a channel that you trust.
The notes and the connections of the account stay.

### Rotate the master key

    docker compose stop chaoz
    docker run --rm chaoz-server key new > master-new.key
    chmod 400 master-new.key
    sudo chown 65532 master-new.key
    docker compose run --rm -v ./master-new.key:/master-new.key:ro chaoz key rotate --new-key-file /master-new.key
    sudo mv master-new.key master.key
    docker compose up -d chaoz

The command `key rotate` runs with the old key and encrypts the data and the store of each user with the new key.
If one step fails, the steps before it get the old key again.
Then the server starts with the new key file.

### Back up the data

    mkdir backup
    sudo chown 65532 backup
    docker compose stop chaoz
    docker compose run --rm -v ./backup:/backup chaoz backup /backup/copy-1
    docker compose start chaoz

The copy has the database, the attachments, and the store of each user.
The copy is encrypted with the same master key.
Keep the master key in a different place than the copy.

### Delete an account

    docker compose exec chaoz /chaoz-server account delete alice --yes

The command removes the account, its sign-in data, its connections, its entries in the directory of the notes, and its store.
You cannot undo it. If the user can change their mind, make a backup first.

## Files

| Path in the data directory | Content |
|---|---|
| `server.db` | The encrypted database |
| `blobs/` | One sealed file for each attachment |
| `users/ID.db` | The encrypted store of the notes of one user |
| `tls/cert.pem` | The self-signed certificate, public |
| `tls/key.sealed` | The key of the certificate, sealed |

## Caveats

- The operator of the server and each person with the master key can read all data (ADR-026).
- A client that connects to port 8443 directly sees a self-signed certificate and refuses it. Use the direct port only behind a proxy or for a test.
- `trusted_proxies` must hold only the proxy. A wider network lets each host in it set the client address.
- After `cert new`, the proxy refuses the server until it has the new `cert.pem`.
- The UDP port of the proxy must be open for HTTP/3. A client with no UDP path uses HTTP/2.
- The rate limit counts in memory. A restart of the server sets the counts to zero. The delays of the sign-in are in the database and stay.
- With `registration = "open"`, the registration page shows if a name is taken.
- The one-time password of the admin account is in the log of the container until the first sign-in. Sign in on `/admin` soon after the first start.
- The lockout of `/admin` counts the client address. With no `trusted_proxies`, the proxy is the address of all clients, and wrong sign-ins of one client lock out all of them. A lockout does not close the pages of the users.
- The server measures the storage on the disk. A store file does not get smaller when the user removes notes, so a removal gives no room. Give the account a higher limit.
- The total limit does not count the central database, the certificate, and the extra bytes of the sealed attachments. Set `limits.total_bytes` 10 percent lower than the volume, or more.
- An attacker on the address of the administrator can lock the administrator out for `limits.admin_lockout_seconds`. Use `admin_allow`, or wait, or run `admin reset` on the server, which does not end a lockout.
- A person who knows the name of an account can make its owner wait, 15 minutes at most for each try. A passkey sign-in has no delay for a name.
- With no `trusted_proxies`, all users behind the proxy have one address and one delay.
- A server built with `cargo build` and no earlier `web/app/build.sh` has no web client and answers 503 under `/app`.
- The passkey pages need a current browser. The tests use an authenticator in software, not a browser.
- A user cannot change a password on the account page. Run `account reset` for the user.
- A registration that waits for its TOTP code is in memory. A restart of the server ends it.
- `backup` and `key rotate` open the database themselves. Stop the server first.
- A move of an item between two notes is in the batches of both notes. If the server takes the first batch and refuses the second, the client sends both again.
- An item in the trash keeps its text changes on the device until a restore (F028).
- A live channel with no token gets only the heartbeat.
- The provider of an agent reads each note that the agent reads. The scope of the endpoint is the only limit.
- The text of a shared note can hold instructions that mislead an agent. Add shared notes and the right to write only for an agent that you trust.
- A long token gives each holder the rights of the endpoint until you remove the token. If the agent can do OAuth, use OAuth.
- The server offers no stream of MCP messages from the server. Agents that need one do not work.

## See also

`docs/principles.md`, ADR-026, ADR-027, ADR-028, ADR-029, ADR-030, ADR-031, ADR-034
