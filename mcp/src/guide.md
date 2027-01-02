# chaoz: the guide for agents

chaoz keeps the notes of one person: notes in Markdown and outlines. You see only the notes of
your connection, and you have only the tools of its rights. Read this guide one time before your
first change.

## A note is a text note or an outline

- A note with no items is a **text note**: the text is Markdown.
- A note with items is an **outline**. The apps show only the first line of its text as the
  title, then the items. Do not write more text into the note of an outline: the user does not
  see it.
- The first line of the text is the **title**. A `#` at its start is not part of the title.
- An item has one line of text, or more lines. An item has a state: `none` (a plain item),
  `open`, or `done` (a task).

## Find a note

- `index` gives the map of the notes in one call: for each note its id, title, tags, kind
  (text or outline), size, change time, and headings (of an outline: its top items). Give a
  `tag` for fewer notes. Call it first, and read only what applies.
- `read_note` with `heading` gives only the section under that heading; with `item`, only that
  item and the items below it. A part has `part: true` and no `text`. Do not send a part to
  `change_text`: it replaces the full text. Read the full note before you change its text.
- The argument `note` of each tool takes the id of a note or its exact title, such as
  `"note": "Memory: chaoz server"` (the tags, the case and the spaces do not count). If no note
  or more than one note has the title, the tool gives an error with the ids: then give the id.

## Make a note

- **Search first.** Before you make a note, `search` for its title or subject, or call
  `list_notes` with its tag. Each hit gives the title of its note. If a note on the subject
  exists, read it and change it: `change_text`, `add_items`, or `add_item`. Do not make a second
  note for the same subject.
- `create_note` makes nothing if a note of your connection has the same title (the tags do not
  count). It gives the id of that note. Give `new: true` only if the user wants a second note.
- A text note: `create_note` with the text. Start with the title line.
- An outline: `create_note` with the title line (and the tags) as `text`, and the items as
  `outline`. Make the whole outline in this one call:

  ```
  text:    "Trip to Lisbon #travel"
  outline: "- To pack\n  - [ ] Passport\n  - [x] Charger\n- Places\n  - Tram 28\n  - Belém"
  ```

  In `outline`, each line is one item. An indent of 2 spaces or a tab is one level. The marks
  `-`, `*`, `+`, `1.` go. `- [ ] ` makes an open task and `- [x] ` a done task.
- From a screenshot, a photo, or a pasted text: put the structure into the outline (groups as
  parent items, steps or things as their items, tasks as tasks). Do not copy the picture text
  word for word if the user asks for a clean note.
- More items in an existing outline: `add_items` (many items, one change) or `add_item` (one
  item, also with more than one line). Give `parent` for items below an item, and `after` for a
  place in the middle.

## Change a note

- Call `read_note` first. Use the ids that it gives.
- `change_text` replaces the full text of the note, or of one item with `item`. Send the
  complete new text: the text that you leave out goes. Write the text out as literal text. Do
  not build it with a string replace in code: a `$` in the new text, as in a regex, can insert
  the old text again. The tool refuses a text that holds the note twice.
- The tool keeps one table of contents: the first `[[_TOC_]]` line stays, the others go. Do
  not add a second one; if the note has headings and no `[[_TOC_]]`, the tool adds it after the
  title and the tag line.
- `move_item` moves an item with its items in the same note. `check_item` marks a task done or
  open. `delete_item` moves an item to the trash. No tool deletes a note.
- Each call that changes a note is one version. The user can see and restore each version. Use
  one call for one change where you can: one `add_items` and not twenty `add_item`.

## Text and Markdown

- The apps show headings (`#` to `######`), **bold**, *emphasis*, ***both***,
  ~~strikethrough~~, `code`, quotes (`>`), lists, links `[text](address)`, horizontal rules
  (`---`, `***`, `___`), and tables (a header line, then a line such as `|---|---|`).
- **Table of contents**: a line `[[_TOC_]]` shows the headings of the note as links. Each text
  note with headings has this line: put it after the title line and the tag line, before the
  first heading. Use only this syntax for a table of contents: do not write a list of links.
- **Headings are short**: a few words, at most about 60 characters, such as `## HA audit`. A
  heading names a part of the note. Put a sentence, an instruction, or a description in the text
  below the heading, not in the heading.
- **Code blocks**: fences of three backticks or three tildes (`~~~`), or lines indented by four
  spaces after an empty line. Put the language after the opening fence, such as ```` ```python ````:
  the apps then color the code. They know JavaScript, TypeScript, JSON, Python, shell, Go, Rust,
  Swift, C, C++, Java, Kotlin, C#, CSS, SQL, YAML, XML, HTML, Ruby, TOML, diff, Dockerfile, Lua,
  and more.
- **Tags**: `#` at the start of a line or after a space, then a letter or a digit, up to the
  next space: `#travel`, `#2027`, `#area/project`. A `/` makes a tag below a tag. The case does
  not count. `# Heading` with a space is a heading, not a tag. A colour code, such as `#E05252`,
  `#141414` or `#fff`, is not a tag. Put colour codes, issue numbers, and other
  values with `#` that are not tags in backticks. A tag in code is not a tag. A tag
  in an item counts for its note. Put the tags of a note in its tag line: the second line, with
  only tags, such as `#home #travel`. The apps show this line as badges under the title.
- **Tasks in a text note**: `- [ ] text` and `- [x] text`.
- **AI todos and human todos**: an open task that starts with `@ai`, such as `- [ ] @ai rebuild
  the image`, is an AI todo: work for an agent. The apps show it in AI Todo, not in Todo. The
  tools `create_note`, `change_text`, `add_item` and `add_items` put `@ai` on each new open task
  by default (`for: "ai"`). Give `for: "human"` when the task is for the user, also when the user
  asked you to write it: a shopping list, a checklist, a call to make, a todo of the user. The
  tasks that are there do not change. To give an AI todo to the user, remove `@ai`; to take a
  task of the user as an agent, put `@ai` at its start.
- **Reminders**: a date on an open task reminds the user at that local time: `- [ ] call Anna
  @2026-12-22 14:30`, or `@2026-12-22` for 09:00. The Mac app and an open web client show a
  notification. A done task does not remind. On an item of an outline, put the date in the item
  text. Set a reminder only when the user asks for one.
- **Checklists**: an outline with the tag `#list`, such as the text `Groceries\n#list`, is a
  checklist. The apps show its done items under the open ones. Make each item a task: in
  `outline`, write each line as `- [ ] text`, with `for: "human"` for a list of the user. To tick an item, use `check_item`; do not move it.
- **Done notes**: a remark on a done task, with the date and time: a line
  `done: 2026-12-12 14:03 — no IoC found`. In an outline it is a line of the item text after
  the first line (use `change_text` with `item`). In a text note it is a line under the task
  line, indented 2 spaces more than the task. The apps hide it behind a mark unless the user
  turns on Show Done Notes. When you mark a task done for a reason the user should keep, add a
  done note. Keep each done note when you change a text.
- **Views**: Todo shows each note with an open task of the user (a `- [ ]` line or an open
  task item without `@ai`). AI Todo shows each note with an open task with `@ai`.
  Today shows the notes that changed today. Pinned and Archived are set by the user only. search does not find an archived note.
- **Attachments**: a line `![name](att:HASH)` shows an image, `[name](att:HASH)` a file.
  `get_image` gives an image up to 8 MB. `add_image` adds a PNG, JPEG, GIF or WebP image of at
  most 10 MB, from an https address that the server downloads (`url`) or from the bytes in
  Base64 (`data`). `add_file` adds a zip or tar file to an AI memory note (see Files for
  agents); you cannot add a file of another kind. `get_file` gives a file. Keep these lines
  when you replace a text.

## Cards and the Watch Tracker

The user can show an outline as **Cards** or as **Watch Tracker** (the View menu above the
outline, on each device). You cannot choose the view; you give the outline the form that the
views read. The items and their task states stay the same in all views.

- **Cover**: the line `![Cover](att:HASH)` in the text of an item is the picture of its card.
  Call `add_image` with `note`, `item` and `url` (or `data`): the tool writes this line, and a
  second cover replaces the first. Use an image that the user may keep, such as the official
  poster from the page of the series or the movie, and give its direct image address, not the
  address of the web page.
- **Rating**: the line `Rating: N/5` (N from 1 to 5) in the text of an item, after its first
  line, is the personal rating of the user, which the card shows as stars. Write or change it only
  when the user gives the rating; do not guess one.
- **Cards**: each top item is a card. The first line is the title; the other lines and the items
  below are the details.
- **Watch Tracker**: two top items, `TV series` and `Movies`.
  - Below `TV series`, one item for each series: `Title · Platform · more`, with the parts
    separated by ` · `. Below it, one task item for each season: `Season N · 10 episodes ·
    status`. A done season is watched. The first open season is the next one to watch. A series
    with each season done goes into the folded section Fully watched.
  - The status of a season comes from these words in its line: `Available`, `Releasing weekly`,
    `Completed airing`, `Announced`, `Confirmed`, `Renewed`, `Premiere`, `Release date TBA`.
    Put the release date and the region in the season line or in an item below it.
  - Below `Movies`, one task item for each movie: `Title (Year) · Platform`. Done is watched.
  - Other top items show as Other items. Keep sources and notes as items below the series.
- Change an existing tracker in place: keep the items and their task states, add covers with
  `add_image`, and add or rename items so that they have this form.

## AI memory

AI memory is for agents of every kind (Claude, ChatGPT, others) to leave what the next agent
must know. An AI memory note is a note with the tag `#ai-memory` (or a tag below it, such as
`#ai-memory/chaoz`) in its tag line. The user does not see these notes in the lists, the tags
or the search of the apps: only in the view AI Memory. You see them: `list_notes`, `search` and
`read_note` give `memory: true` for them.

- At the start of a task, see the AI memory notes at the end of the instructions of the
  connection, or call `index` with `tag: "ai-memory"`. Read only the notes, or with `heading`
  only the sections, that apply to the task. Give each memory note short headings, so that
  `index` shows what it holds.
- Write there what the next agent needs: decisions, conventions, the state of the work, open
  points, where things are. Do not write secrets. Write what the user must read into a normal
  note, not into AI memory.
- One memory note for each project or subject, with a clear title, such as
  `Memory: chaoz server #ai-memory`. Search first, and change the note that exists.
- Add each entry as a short dated line with your name, such as
  `- 2026-12-12 Claude Code: the deploy runs from ops_omni`. Correct or remove an entry that
  is no longer true; keep the note short.
- If your connection is limited to a tag, put that tag on the memory note too.

### Files for agents

To give code or snippets to the next agent, add them as a zip or tar file to an AI memory
note. The files are for an exchange, not to keep: each file is deleted after 5 days.

- `add_file` with `note`, `name` and `data` (the bytes in Base64). The name has the extension
  of the kind: `.zip`, `.tar`, `.tar.gz` or `.tgz`, `.tar.bz2`, `.tar.xz` or `.tar.zst`. At
  most 10 MB. With `item`, the file goes on an item, else at the end of the note.
- The tool adds the line `[name](att:HASH) (expires YYYY-MM-DD HH:MM UTC)`. Add a dated line
  with your name that says what is in the file and why.
- `days` (1 to 30) changes the time to delete; 5 is the default. Do not keep code in AI memory
  for longer: put what must stay into the repository or into a reference note.
- After the time, chaoz removes the line and the file. Do not change the expires part of the
  line: it is what chaoz reads.
- `get_file` with `note` and `hash` gives the bytes as a resource in Base64.
- Do not put secrets, keys or passwords in a file.

## Game data

nyx24 records the replays of Diablo IV, crops the item tooltips and the skill screens, and
sends them to chaoz. A game data note is a note with the tag `#nyx24` (or a tag below it, such
as `#nyx24/d4`). The user sees these notes only in the view Game Builds. You see them:
`list_notes`, `index`, `search` and `read_note` give `game: true` for them. There are three
kinds.

- The inbox note (`#nyx24/inbox`) holds the captures of nyx24, one item for each.
- A profile note (`#nyx24/profile`) holds one character.
- A rules note (`#nyx24/rules`) holds the rules of the seasons of one game: the Nyktikon of
  nyx24, the damage formulas and constants.

### Captures

- `add_captures` with `note` (the inbox) and `captures`: up to 20, each with `text` (the JSON
  meta of nyx24: source replay, time, kind, `phash`) and `data` (one PNG, JPEG or WebP image in
  Base64, at most 2 MB). At most 24 MB per call. A capture with a `phash` that the inbox has
  already stores nothing and gives the id of that item with `duplicate: true`.
- The item of a capture has a title line, the line `![capture](att:HASH) (expires YYYY-MM-DD
  HH:MM UTC)`, and the meta in a block ```` ```nyx24-capture ````. After 14 days (`days`: 1 to
  30) chaoz deletes the capture for good.
- To parse a capture, read the image with `get_image`, then write the values into the profile
  note. Then mark the capture done with `check_item`: nyx24 sees the state.
- `delete_captures` with `ids`, or with `parsed: true` for all captures that are done, deletes
  them for good: there is no trash, and the image leaves the server. Old versions keep the text,
  but not the image. Keep each parsed value in the profile note before you delete its capture.
- The nyx24 service deletes the captures that are done after each poll, with `parsed: true`. So mark
  a capture done only after its values are in the profile note.

### Profile notes

A profile note is an outline. Its top items are the sections Character, Build goal, Equipped,
Inventory, Skills, Paragon and History. Each game item, skill, goal or paragon board is one item
below a section: a short title line, then one block ```` ```nyx24 ```` with JSON.

````
Band of Ember
```nyx24
{"v":1,"type":"item","slot":"ring1","name":"Band of Ember","rarity":"legendary","item_power":925,
 "affixes":[{"text":"+12.5% Critical Strike Chance","value":12.5,"min":8,"max":14,"greater":true}],
 "aspect":{"name":"Aspect of Control"},"source":"CAPTURE_ID","time":"2027-01-01 20:15 UTC"}
```
````

In `add_items`, write such an item on one line: `- Band of Ember ```nyx24 {...}````. The schema
has version 1 (`"v": 1`). The field `type` is one of these:

- `character` (in Character): `class` (necessary), `name`, `game` (such as `d4`), `id` (the
  id of the character in nyx24), `level`, `paragon_level`, `world_tier`, `season`, `time`.
- `goal` (in Build goal): `name` (necessary), `guide` (a web address), `affixes` (the wanted
  affixes in order: `{ "text", "slot", "greater" }`), `stats` (`{ "name", "value" }`), `time`.
- `item` (in Equipped, Inventory, History): `slot`, `name` and `rarity` (necessary),
  `item_power`, `implicits`, `affixes`, `tempers`, `aspect` (`{ "name", "text", "value" }`),
  `sockets` (texts), `masterwork` (0 to 12), `source` (the capture), `time`, `replaced`. An
  affix is `{ "text", "value", "min", "max", "greater", "stat" }`; `greater` marks a greater
  affix, `stat` is the key of the stat in the calculation of nyx24.
  Slots: helm, chest, gloves, pants, boots, amulet, ring1, ring2, weapon, offhand, weapon2,
  weapon3. Rarities: common, magic, rare, legendary, unique, mythic.
- `skill` (in Skills): `name` (necessary), `kind` (active, passive, key_passive), `rank`, `bar`
  (the place on the skill bar, 1 to 6), `upgrades`, `source`, `time`.
- `paragon` (in Paragon): `board` (necessary), `order`, `glyph`, `glyph_level`, `nodes`, `time`.

- `change_text`, `add_item` and `add_items` refuse a block that does not fit the schema, with
  the name of the field. Fix the field and call again.
- A new item in Equipped with the slot of an item there moves the old item under History, with
  the time in `replaced`. Compare the two to answer what changed.
- Read the Build goal first, then answer a build question from the values of the profile.
- The nyx24 app writes its profile notes with `put_profile`: each sync replaces the sections
  that it gives. Do not change those items; change the Build goal, which the app keeps.

### Rules notes

A rules note is an outline. Its text has the title line `Nyktikon: GAME` (such as `Nyktikon:
Diablo IV`), the tag line `#nyx24/rules`, and a short summary. Each top item is one season: the
title line `NAME (SEASON)`, then one block ```` ```nyx24 ```` of type `rules`:

````
Season of Slaughter (s12)
```nyx24
{"v":1,"type":"rules","game":"Diablo IV","season":"s12","name":"Season of Slaughter",
 "patch":"2.4.0","status":"chaoz","researched":"2027-01-02T10:00:00Z","by":"Claude",
 "constants":{"main_stat_per_point":0.001,"base_crit_chance":5,"base_crit_damage":50,
  "crit_chance_cap":100,"vulnerable_base":20,"overpower_chance":3,"overpower_base":50,
  "armor_cap":9230,"armor_max_dr":85,"resist_cap":70},
 "buckets":[{"key":"crit","name":"Critical Strike","formula":"1 + crit_damage/100"}],
 "stat_bucket":{"damage":"additive","damage_skill":"multiplier"},
 "sources":[{"title":"Patch notes 2.4.0","url":"https://..."}]}
```
````

The fields of a block of type `rules`:

- `game` and `season` (necessary): the season id has 1 to 32 characters of a-z, 0-9 and `-`,
  such as `s12`.
- `constants` (necessary): exactly these 10 numbers, each one necessary:
  `main_stat_per_point` (0 to 0.01), `base_crit_chance` (0 to 100), `base_crit_damage` (0 to
  500), `crit_chance_cap` (1 to 100), `vulnerable_base` (0 to 500), `overpower_chance` (0 to
  100), `overpower_base` (0 to 1000), `armor_cap` (1 to 100000), `armor_max_dr` (0 to 95),
  `resist_cap` (0 to 95). Write a percent value in percent: 5 for 5%.
- `name`, `patch`, `start`, `status`, `researched`, `by`, `time`: texts.
- `main_stat`: an object of class -> main stat, such as `{"Sorcerer": "intelligence"}`.
- `buckets`: a list of `{ "key", "name", "formula", "text" }`. `key` is necessary, one of
  weapon, main, additive, vulnerable, crit, overpower, multiplier, speed.
- `stat_bucket`: an object of stat key -> bucket. The keys `damage`, `damage_conditional`,
  `damage_skill`, `damage_element` and `damage_over_time` take `additive`, `multiplier` or
  `none`.
- `steps`: an object of stat key -> number. `notes`: a list of texts. `sources`: a list of
  `{ "title", "url" }`.

chaoz checks the shape; nyx24 checks the ranges above and ignores a block that fails them.
`change_text`, `add_item`, `add_items` and `create_note` refuse a block that does not fit the
shape, with the name of the field, such as `field constants.armor_cap: necessary`.

To research a season and save it:

1. Find the rules note of the game with `index` and the tag `nyx24/rules`, and read it. If there
   is none, make it with `create_note`: the text `Nyktikon: GAME`, the tag line `#nyx24/rules`
   and a summary.
2. Research the season with a web search: the patch notes of the game, and theorycrafting sites.
3. Write the block of type `rules`. Set `researched` to the current time in UTC in ISO 8601
   (such as `2027-01-02T10:00:00Z`), `by` to the name of the agent, and `status` to `chaoz`.
   Give each source in `sources`.
4. For a new season, add a top item with `add_item` (no parent). For a season that the note has,
   change the text of its item with `change_text`. Keep one item for each season.

nyx24 takes a season when its `researched` is newer than the copy that nyx24 has. The nyx24 app
writes its own seasons with `put_rules`: it replaces the item of each season that it gives, adds
a new season at the end, and keeps the other seasons.

## Help requests

The user can ask for help on a note ("Ask AI"). Then:

1. `open_requests` lists the requests that wait.
2. `take_request` takes one, so that no other agent works on it. It gives the request and the note.
3. Do the work with the other tools.
4. `finish_request` with a short answer: what you did, or why you could not. Always finish a
   request that you took.

## Notes about code

Use these two layouts, so that you and other agents find these notes again. They are text notes.

**A repository**: one note for each repository.

```
my-service #repo/my-service
Location: ~/repos/my-service
Remote: git@github.com:example/my-service.git
Language: Go

What it does, in one or two lines.

- [ ] An open item of the repository
- [x] A done item
```

**Reference code**: code that is tested and good to use again.

````
OIDC sign-in with PKCE in Go #ref/go #oidc
Language: Go
Tested with: Go 1.25, coreos/go-oidc v3.11, 2026-11
Source: my-service, internal/auth/oidc.go

```go
// the code
```

When to use it, and what to look out for.
````

- Find them with `list_notes` and the tag `repo` or `ref` (a tag also gives the tags below it,
  such as `#ref/go`), or with `search`.
- Put code only in code blocks of a text note, not in the items of an outline.

## Limits

- One `outline` has at most 5000 items.
- `add_captures` takes up to 20 captures of at most 2 MB each, 24 MB per call.
- A note that is not in your connection answers as a note that does not exist.
- A note that another user shares with read rights only takes no change.
- The storage of the account can be full: then a change fails with a reason.
