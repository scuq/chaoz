<script>
  // The window of the web client: the sidebar, the note list, and the note, as in the app.
  import { onMount } from "svelte";
  import { start, call, stop } from "./lib/store.js";
  import { allowed, guide } from "./lib/gate.js";
  import { saver } from "./lib/saver.js";
  import { watchReminders } from "./lib/reminders.js";
  import { Outline } from "./lib/outline.js";
  import { outlineCommands } from "./lib/outlinekeys.js";
  import { markdown, opml, fileName, download, backupAll } from "./lib/export.js";
  import { measureKeys } from "./lib/editor.js";
  import { beginSignIn, finishSignIn, signInAnswer } from "./lib/account.js";
  import Account from "./Account.svelte";
  import Palette from "./Palette.svelte";
  import ShareDialog from "./ShareDialog.svelte";
  import HistoryDialog from "./HistoryDialog.svelte";
  import SettingsDialog from "./SettingsDialog.svelte";
  import ContextMenu from "./ContextMenu.svelte";
  import { doneNotesShown, setDoneNotesShown, onDoneNotes } from "./lib/donenote.js";
  import { formatBarShown, setFormatBarShown, onFormatBar } from "./lib/formatbar.js";
  import * as appSettings from "./lib/settings.js";
  import Sidebar from "./Sidebar.svelte";
  import NoteList from "./NoteList.svelte";
  import NoteView from "./NoteView.svelte";

  let phase = $state("starting"); // starting, refused, ready, busy, error
  const help = guide(navigator.userAgent, navigator.maxTouchPoints);
  let beginning = false;
  // How many times the browser refused, so that the page shows that Try again did its work.
  let refusals = $state(0);
  let problem = $state("");
  let entry = $state({ filter: "all", tag: "" });
  let tags = $state([]);
  // The notes of the view: the ids of all, and the rows near the screen (F055).
  let ids = $state([]);
  let rowMap = $state({});
  let shown = { from: 0, to: 40 };
  // The search of the list: the text, and its results, or null with no search.
  let query = $state("");
  let found = $state(null);
  let searches = 0;
  let palette = $state(false);
  let selected = $state(null);
  // The note in the editor: { id, text, at }. The text is that of the moment the note opened.
  // A note with items is { id, outline }, with the copy of its outline (F058).
  let note = $state(null);
  // A different text of this note from a different tab.
  let remote = $state(null);
  let hide = $state(localStorage.getItem("chaoz-hide") === "1");
  // The settings of the theme and the text (F064).
  let settings = $state(appSettings.load());
  appSettings.apply(settings);
  let saved = $state("saved");
  let noteView = $state(null);
  // The share mark and the read-only state of the open note (F057).
  let meta = $state({ readOnly: false, share: null });
  let dialog = $state(null); // share, history, settings, or null
  // A message for the user, such as a change that the server refused.
  let notice = $state("");
  // On a narrow screen one part shows at a time.
  let part = $state("list"); // sidebar, list, note
  const save = saver(call, (s) => (saved = s));
  /// The steps of one command of an outline go to the store in one call.
  const outlineEdit = (steps) => call("outlineEdit", steps);
  /// The outline of a note: [id, parent, text, state], the note first. The worker gives it as one
  /// JSON text, which crosses to the page faster than many arrays.
  const outlineRows = async (id) => JSON.parse(await call("outline", id));
  /// The host of the view Game Builds (F124): the inbox note of nyx24 for a profile, and the size
  /// of an attachment on this device.
  const game = {
    async inbox() {
      for (const id of await call("noteIds", { filter: "game" })) {
        const rows = await outlineRows(id);
        if (/(^|\s)#nyx24\/inbox(\s|$)/im.test(rows[0][2])) {
          const box = { model: new Outline(rows, outlineEdit) };
          box.run = async (steps) => {
            await outlineEdit(steps);
            box.model = new Outline(await outlineRows(id), outlineEdit);
            if (note?.id === id) await reloadOutline(await outlineRows(id));
          };
          return box;
        }
      }
      return null;
    },
    sizeOf: async (hash) => (await call("attachment", hash))?.size ?? null,
    /// Sync Images: the images of the captures of an inbox note come to this device (F127).
    async fetchImages(note) {
      const hashes = await call("getAttachments", note, true);
      hashes.forEach((h) => dispatchEvent(new CustomEvent("chaoz-attachment", { detail: h })));
      return hashes.length;
    },
  };
  // The state of the sync, from the worker.
  let sync = $state({ signedIn: false, user: "", phase: "off", step: "", done: 0, of: 0, pending: false, full: false, waiting: [], usage: null, last: 0, problem: "" });
  let accountProblem = $state("");

  async function signIn() {
    accountProblem = "";
    try {
      await beginSignIn();
    } catch (e) {
      accountProblem = `The sign-in did not start: ${e.message}`;
    }
  }

  async function signOut() {
    sync = await call("signOut", false);
  }


  async function refresh() {
    const midnight = new Date().setHours(0, 0, 0, 0);
    const [nextIds, nextTags] = await Promise.all([call("noteIds", { ...entry, since: midnight }), call("tags")]);
    // The rows near the screen first, so that the list does not show empty rows for a moment.
    // At least a screen of rows: an empty list asked for none.
    const near = nextIds.slice(shown.from, Math.max(shown.to, shown.from + 40));
    const rows = near.length ? await call("rows", near) : [];
    ids = nextIds;
    tags = nextTags;
    rowMap = Object.fromEntries(rows.map((r) => [r.id, r]));
    if (query.trim()) await search(query);
    else if (!nextIds.includes(selected)) await select(nextIds[0] ?? null, false);
  }

  /// The list draws the rows from `from` to `to`: gets those that it does not have.
  async function need(from, to) {
    shown = { from, to };
    const missing = ids.slice(from, to).filter((id) => !rowMap[id]);
    if (!missing.length) return;
    const rows = await call("rows", missing);
    rowMap = { ...rowMap, ...Object.fromEntries(rows.map((r) => [r.id, r])) };
  }

  /// The search of the list: the notes that match, after each key. An answer that comes after
  /// a newer search does not show.
  async function search(text) {
    query = text;
    const mine = ++searches;
    if (!text.trim()) {
      found = null;
      return;
    }
    const rows = await call("search", text, 100, entry.filter === "game");
    if (mine === searches) found = rows;
  }

  /// Opens a note of the list. A row of a search opens at its match.
  function openRow(id, show = true) {
    const hit = found?.find((r) => r.id === id);
    return select(id, show, hit && hit.at >= 0 ? hit.at : 0, hit && hit.at >= 0 ? hit.length : 0);
  }

  /// Opens a note in the editor, with the cursor at the offset `at`, and `length` characters
  /// selected from there.
  async function select(id, show = true, at = 0, length = 0) {
    await dropEmpty(id);
    selected = id;
    remote = null;
    meta = id ? await noteMeta(id) : { readOnly: false, share: null };
    // A note with items is an outline, a note without items a text note (ADR-023).
    const rows = id ? await outlineRows(id) : null;
    note = !id ? null : rows.length > 1 ? { id, outline: new Outline(rows, outlineEdit), focus: show } : { id, text: rows[0][2], at, length, focus: show };
    if (show && id) part = "note";
    // The attachments that the device does not have, also those over 16 MB, come now.
    if (id && sync.signedIn) {
      call("getAttachments", id).then(
        (hashes) => hashes.forEach((h) => dispatchEvent(new CustomEvent("chaoz-attachment", { detail: h }))),
        () => {},
      );
    }
  }

  async function noteMeta(id) {
    const [readOnly, rows] = await Promise.all([call("readOnly", id), call("rows", [id])]);
    return { readOnly, share: rows[0]?.share ?? null };
  }

  /// The server refused changes of notes that the user can only read: the store took them
  /// back. The user sees it.
  async function refused(notes) {
    const rows = await call("rows", notes);
    const names = rows.map((r) => `"${r.title}"`).join(", ");
    notice = `The server refused your change of ${names}: you can only read ${notes.length === 1 ? "this note" : "these notes"}. The change was taken back.`;
  }

  async function view(next) {
    entry = next;
    part = "list";
    query = "";
    found = null;
    await refresh();
  }

  // The notes that the user made here and did not write in yet.
  const fresh = new Set();

  /// A note that the user made and left empty goes to the trash when the user leaves it, so
  /// that no empty notes collect in the list.
  async function dropEmpty(next) {
    const left = note?.id;
    if (!left || left === next || !fresh.has(left)) return;
    fresh.delete(left);
    await save.idle();
    if (!(await call("text", left)).trim()) await call("trash", left);
  }

  /// A new note, with no title and no question (principle 2). An empty note that the user made
  /// here and that is open is used again.
  async function create() {
    if (note && fresh.has(note.id) && !(noteView?.text() ?? "").trim()) {
      part = "note";
      return noteView?.focus();
    }
    const id = await call("create", "");
    fresh.add(id);
    if (entry.filter !== "all") entry = { filter: "all", tag: "" };
    query = "";
    found = null;
    await refresh();
    await select(id);
  }

  // The list shows a change of the text soon, not at each key.
  let listTimer = 0;
  function listSoon() {
    clearTimeout(listTimer);
    listTimer = setTimeout(refresh, 400);
  }

  function edited(id, changes, text) {
    save.push(id, changes, text);
  }

  /// The store changed. A change of a different tab can be in the note of the editor.
  async function changed(mine) {
    if (phase !== "ready") return;
    if (mine) return listSoon();
    await refresh();
    if (note && selected === note.id) {
      // The note can be gone: the user left it, or its owner ended the share.
      if (!ids.includes(note.id) && !(found ?? []).some((r) => r.id === note.id)) return select(ids[0] ?? null, false);
      meta = await noteMeta(note.id);
      if (note.outline) {
        const m = note.outline;
        await m.idle();
        const rows = await outlineRows(note.id);
        if (note?.outline !== m) return;
        if (rows.length < 2) return select(note.id, false);
        if (!m.same(rows)) reloadOutline(rows);
        return;
      }
      const rows = await outlineRows(note.id);
      // A different device made the note an outline.
      if (rows.length > 1) return select(note.id, false);
      remote = { text: rows[0][2] };
    }
  }

  // The commands for one note (F080): pin, archive, trash, and put back. They act on the open
  // note; a right click on a note in the list opens it first, as in the Mac app.
  let context = $state(null);

  async function noteFlag(method, on) {
    if (!note) return;
    await Promise.all([save.idle(), note.outline?.idle()]);
    await call(method, note.id, on);
    await changed(false);
  }
  const togglePin = () => noteFlag("setPinned", !rowMap[note?.id]?.pinned);
  const toggleArchive = () => noteFlag("setArchived", !rowMap[note?.id]?.archived);
  const trashNote = () => noteFlag("trash");
  const putBack = () => noteFlag("putBack");

  /// The commands of the menu of a note, for the note that is open.
  function noteCommands() {
    if (!note) return [];
    const row = rowMap[note.id] ?? {};
    if (entry.filter === "trash") return [{ title: "Put Back", run: putBack }];
    return [
      { title: row.pinned ? "Unpin Note" : "Pin Note", run: togglePin },
      { title: row.archived ? "Move Out of the Archive" : "Archive Note", run: toggleArchive },
      "-",
      { title: "Export as Markdown", run: () => exportNote("md") },
      { title: "Export as OPML", run: () => exportNote("opml") },
      { title: "Export as PDF", run: () => exportNote("pdf") },
      "-",
      { title: "Move Note to Trash", run: trashNote },
    ];
  }

  /// Show Done Notes (F091): one switch for each editor and outline of the page.
  let doneShown = $state(doneNotesShown());
  onDoneNotes((on) => (doneShown = on));
  const toggleDoneNotes = () => setDoneNotesShown(!doneNotesShown());
  // The format bar of a text note (F096).
  let barShown = $state(formatBarShown());
  onFormatBar((on) => (barShown = on));

  /// The menu of a right click in the text or on an item of the open note (F091).
  function textContext(x, y, { task = true } = {}) {
    if (!note || meta.readOnly) return;
    context = {
      x,
      y,
      items: [
        ...(task ? [{ title: "Done with a Note", run: () => noteView?.command("doneNote") }] : []),
        { title: doneShown ? "Hide Done Notes" : "Show Done Notes", run: toggleDoneNotes },
      ],
    };
  }

  async function openContext(id, x, y) {
    if (id !== note?.id) await openRow(id, false);
    context = { x, y, items: noteCommands() };
  }

  /// A new copy of the outline from the store, which the view takes with its state.
  function reloadOutline(rows) {
    const next = new Outline(rows, outlineEdit);
    noteView?.reloadOutline(next);
    note.outline = next;
  }

  /// The store refused a command of the outline: the outline shows the store again.
  async function outlineFailed(e) {
    notice = `The outline did not change: ${e?.message ?? e}`;
    if (note?.outline) reloadOutline(await outlineRows(note.id));
  }

  /// A text note becomes an outline, and an outline a text note (ADR-023).
  async function convert() {
    if (!note || meta.readOnly) return;
    const id = note.id;
    if (note.outline) {
      const m = note.outline;
      const text = m.itemsToText();
      await m.idle();
      note = { id, text, at: 0, length: 0, focus: true };
    } else {
      await save.idle();
      const m = new Outline(await outlineRows(id), outlineEdit);
      m.onfail = outlineFailed;
      const made = m.linesToItems();
      // A note of one line gets an empty first item to type in.
      if (!made.length) m.add("child", m.note);
      note = { id, outline: m, focus: made.length ? true : "edit" };
    }
    fresh.delete(id);
    listSoon();
  }

  /// Export (F060): the note with its outline as a Markdown or an OPML file, from the store.
  async function exportNote(kind) {
    if (!note) return;
    await Promise.all([save.idle(), note.outline?.idle()]);
    if (kind === "pdf") {
      // The server typesets the PDF (F095): it needs an account.
      if (!(await call("server"))) {
        notice = "Export as PDF needs an account on a server: sign in under Settings › Account.";
        return;
      }
      notice = "Making the PDF…";
      try {
        const bytes = await call("pdf", note.id);
        const text = await call("text", note.id).catch(() => "");
        download(fileName(text || "note", "pdf"), bytes, "application/pdf");
        notice = "";
      } catch (e) {
        notice = `The PDF could not be made: ${e?.message ?? e}`;
      }
      return;
    }
    const m = new Outline(await outlineRows(note.id), outlineEdit);
    const text = m.noteText;
    if (kind === "opml") download(fileName(text, "opml"), opml(text, m.note.children), "text/x-opml");
    else download(fileName(text, "md"), markdown(text, m.note.children), "text/markdown");
  }

  /// A change of Settings: it applies and stays at once. The editor measures its lines again.
  function changeSettings(next) {
    settings = appSettings.clean(next);
    appSettings.apply(settings);
    appSettings.save(settings);
    requestAnimationFrame(() => noteView?.view()?.requestMeasure());
  }

  function toggleHide() {
    hide = !hide;
    localStorage.setItem("chaoz-hide", hide ? "1" : "0");
  }

  function focusSearch() {
    part = "list";
    queueMicrotask(() => document.querySelector(".list input")?.focus());
  }

  // Each command of the client, for the palette (principle 3) and with its key (principle 5).
  // The keys use Alt, because a browser keeps keys such as Cmd+N and Ctrl+N for itself.
  const mac = /Mac|iPhone|iPad/.test(navigator.platform);
  const key = (letter) => (mac ? `⌥${letter}` : `Alt+${letter}`);
  const cmd = (letter) => (mac ? `⌘${letter}` : `Ctrl+${letter}`);
  /// A command of the editor: it works when a note is open.
  const format = (title, name, keyText, code, mod = "alt") => ({ title, key: keyText, code, mod, run: () => noteView?.command(name) });
  const views = [["all", "All Notes"], ["untagged", "Untagged"], ["todo", "Todo"], ["aitodo", "AI Todo"], ["today", "Today"], ["pinned", "Pinned"], ["shared", "Shared"], ["archived", "Archive"], ["memory", "AI Memory"], ["game", "Game Builds"], ["trash", "Trash"]];
  let commands = $derived([
    { title: "New note", key: key("N"), code: "KeyN", run: create },
    { title: "Search notes", key: key("F"), code: "KeyF", run: focusSearch },
    { title: hide ? "Show the Markdown characters" : "Hide the Markdown characters", key: key("H"), code: "KeyH", run: toggleHide },
    { title: "Find a note or a command", key: cmd("K"), code: "KeyK", mod: "cmd", run: () => (palette = !palette) },
    // Find in the note (F085): Cmd+F or Ctrl+F, in place of the find of the browser, which does
    // not see the lines and rows that are not on the screen.
    ...(note ? [{ title: "Find in the note", key: cmd("F"), code: "KeyF", mod: "cmd", run: () => noteView?.find("show") }] : []),
    { title: "Settings", key: key(","), code: "Comma", run: () => (dialog = "settings") },
    ...(note && !meta.readOnly ? [{ title: note.outline ? "Make the note a text note" : "Make the note an outline", key: key("O"), code: "KeyO", run: convert }] : []),
    { title: "Back up all notes", run: () => backupAll(call).then((m) => (notice = m), (e) => (notice = `The backup failed: ${e.message ?? e}`)) },
    ...noteCommands().filter((c) => c !== "-" && !c.title.startsWith("Export")),
    ...(note ? [{ title: "Export the note as Markdown", run: () => exportNote("md") }, { title: "Export the note as OPML", run: () => exportNote("opml") }, { title: "Export the note as PDF", run: () => exportNote("pdf") }] : []),
    // The commands of the outline (F059), with the key of each in the command mode. Alt+D is a
    // key of the page; the others are keys of the outline.
    { title: doneShown ? "Hide the done notes" : "Show the done notes", key: key("J"), code: "KeyJ", run: toggleDoneNotes },
    { title: barShown ? "Hide the format bar" : "Show the format bar", run: () => setFormatBarShown(!formatBarShown()) },
    ...(note && !meta.readOnly ? [{ title: "Edit the note, or stop editing it", run: () => noteView?.setEditing(!noteView.isEditing()) }] : []),
    ...(note?.outline
      ? outlineCommands(mac).filter((c) => c.name !== "doneNotes").map((c) => ({
          title: c.title,
          key: c.key,
          ...(c.name === "hideDone" ? { code: "KeyD" } : {}),
          run: () => noteView?.outline()?.run(c.name),
        }))
      : []),
    ...(note
      ? [
          format("Bold", "bold", cmd("B"), "KeyB", "cmd"),
          format("Italic", "italic", cmd("I"), "KeyI", "cmd"),
          format("Code", "code", key("E"), "KeyE"),
          format("Strikethrough", "strikethrough", key("S"), "KeyS"),
          format("Link", "link", key("L"), "KeyL"),
          format("Heading 1", "heading1", key("1"), "Digit1"),
          format("Heading 2", "heading2", key("2"), "Digit2"),
          format("Heading 3", "heading3", key("3"), "Digit3"),
          format("Normal text", "heading0", key("0"), "Digit0"),
          format("Task", "task", key("T"), "KeyT"),
          format("Done or open", "toggleDone", mac ? "⌘↩" : "Ctrl+Enter", "Enter", "cmd"),
          // The key is a key of the editor and of the outline: the palette only names it.
          ...(note.outline ? [] : [format("Done with a note", "doneNote", mac ? "⌘⇧↩" : "Ctrl+Shift+Enter")]),
          format("Bulleted list", "bulletList", key("8"), "Digit8"),
          format("Quote", "quote", key("Q"), "KeyQ"),
          format("Table", "table", key("G"), "KeyG"),
        ]
      : []),
    ...views.map(([filter, title]) => ({ title: `Show ${title}`, run: () => view({ filter, tag: "" }) })),
    ...(sync.signedIn ? [{ title: "Sync now", run: () => call("syncNow") }, { title: "Sign out", run: signOut }] : [{ title: "Sign in", run: signIn }]),
    ...(sync.signedIn && note ? [{ title: "Share note", run: () => (dialog = "share") }, { title: "Show the history of the note", run: () => (dialog = "history") }] : []),
  ]);

  /// The keys of the client. The page gets them before the editor does, so that a key of the
  /// client is not also a key of the editor: Ctrl+K deletes to the end of the line there.
  function keys(e) {
    if (phase !== "ready") return;
    // On a Mac the keys with Cmd, else with Ctrl: on a Mac Ctrl+K stays a key of the text.
    const withCmd = (mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey) && !e.altKey && !e.shiftKey;
    const withAlt = e.altKey && !e.metaKey && !e.ctrlKey && !e.shiftKey;
    const mod = withCmd ? "cmd" : withAlt ? "alt" : null;
    const command = mod && commands.find((c) => c.code === e.code && (c.mod ?? "alt") === mod);
    if (!command) return;
    e.preventDefault();
    e.stopPropagation();
    command.run();
  }

  /// The start (ADR-036): in a tab with no persistent storage the client opens no store, starts
  /// no worker, and keeps no files. It only tells the user how to install it.
  async function begin() {
    // One start at a time: a second one would start a second worker, which finds the store busy.
    if (beginning) return;
    beginning = true;
    try {
      await open();
    } finally {
      beginning = false;
    }
  }

  async function open() {
    if (!(await allowed())) {
      phase = "refused";
      refusals += 1;
      return;
    }
    phase = "starting";
    // The service worker keeps the files of the client, so that it starts with no network.
    if ("serviceWorker" in navigator && import.meta.env.PROD) navigator.serviceWorker.register("/app/sw.js", { scope: "/app/" });
    try {
      const times = await start({
        // A different tab changed the store.
        change: changed,
        event: (m) => {
          if (m.event === "sync") sync = m.state;
          if (m.event === "refused") refused(m.notes);
        },
        role: (r) => (document.documentElement.dataset.role = r),
      });
      await refresh();
      sync = await call("syncState");
      phase = "ready";
      // The reminders of the tasks, while the page is open (F106).
      watchReminders(() => call("reminders"), (note) => {
        entry = { filter: "all", tag: "" };
        refresh().then(() => select(note));
      });
      // The server sent the user back after the consent: the device gets its tokens.
      if (signInAnswer()) {
        try {
          const got = await finishSignIn();
          sync = await call("signIn", got.account, got.access);
        } catch (e) {
          accountProblem = `The sign-in failed: ${e.message}`;
        }
      }
      // The times of the start, for the tests and the benchmarks.
      document.documentElement.dataset.ready = JSON.stringify({ ...times, page_ms: performance.now() });
    } catch (e) {
      phase = e.busy ? "busy" : "error";
      problem = e.message;
    }
  }

  onMount(() => {
    begin();
    // The tests reach the store through the page.
    // The switch in the storage of the page: the address loses its query in a sign-in.
    if (new URLSearchParams(location.search).has("test") || localStorage.getItem("chaoz-test")) {
      window.chaoz = {
        call,
        refresh,
        rows: () => (found ?? ids.map((id) => rowMap[id]).filter(Boolean)).map((r) => r.title),
        count: () => (found ? found.length : ids.length),
        commands: () => commands.map((c) => ({ title: c.title, key: c.key ?? "" })),
        text: () => noteView?.text() ?? "",
        view: () => noteView?.view(),
        // The saves of the editor and the steps of the outline.
        idle: () => Promise.all([save.idle(), note?.outline?.idle()]),
        select,
        sync: () => $state.snapshot(sync),
        meta: () => $state.snapshot(meta),
        /// The outline that shows: its lines, the selection, and the edit; and the times of its
        /// commands.
        outline: () => noteView?.outline()?.snapshot() ?? null,
        outlineTimes: () => noteView?.outline()?.takeTimes() ?? [],
        notice: () => notice,
        measureKeys: () => measureKeys(noteView.view()),
        /// Opens a note at an offset: the time until the editor is there, and until its frame.
        async open(id, at = 0) {
          const t0 = performance.now();
          await select(id, true, at);
          await Promise.resolve();
          const made = performance.now() - t0;
          const frame = await new Promise((ok) =>
            requestAnimationFrame(() => {
              const c = new MessageChannel();
              c.port1.onmessage = () => ok(performance.now() - t0);
              c.port2.postMessage(0);
            }),
          );
          return { made, frame };
        },
      };
    }
    addEventListener("keydown", keys, true);
    const hide = () => stop();
    // A page that comes back from the page cache of the browser has no worker: load it again.
    const show = (e) => e.persisted && location.reload();
    addEventListener("pagehide", hide);
    addEventListener("pageshow", show);
    return () => {
      removeEventListener("pagehide", hide);
      removeEventListener("pageshow", show);
      removeEventListener("keydown", keys, true);
    };
  });
</script>

{#if phase === "ready"}
  <div class="window" data-part={part}>
    <Sidebar {entry} {tags} onselect={view}>
      <Account {sync} problem={accountProblem} onsignin={signIn} onsignout={signOut} onsync={() => call("syncNow")} onsettings={() => (dialog = "settings")} />
    </Sidebar>
    <NoteList {ids} {rowMap} {found} {query} {selected} onselect={openRow} onneed={need} onsearch={search} onmenu={() => (part = "sidebar")} oncreate={create} oncontext={openContext} />
    <NoteView
      bind:this={noteView}
      {game}
      {note}
      {remote}
      {meta}
      signedIn={sync.signedIn}
      onshare={() => (dialog = "share")}
      onhistory={async () => (await save.idle(), (dialog = "history"))}
      {hide}
      reading={settings}
      {saved}
      onedit={edited}
      attach={(bytes) => call("attach", bytes)}
      onhide={toggleHide}
      onconvert={convert}
      onoutline={listSoon}
      onfail={outlineFailed}
      onreread={async () => note?.outline && reloadOutline(await outlineRows(note.id))}
      onopen={(id) => select(id)}
      onback={() => (part = "list")}
      oncontext={textContext}
    />
  </div>
  {#if dialog === "share" && note}
    <ShareDialog note={note.id} title={found?.find((r) => r.id === note.id)?.title ?? rowMap[note.id]?.title ?? "Note"} {call} onclose={async (left) => ((dialog = null), left ? await refresh() : (meta = await noteMeta(note.id)))} />
  {/if}
  {#if dialog === "settings"}
    <SettingsDialog {settings} onchange={changeSettings} {hide} onhide={toggleHide} {sync} openNote={note?.id ?? null} {call} onsignin={signIn} onsignout={signOut} onclose={() => (dialog = null)} />
  {/if}
  {#if dialog === "history" && note}
    <HistoryDialog note={note.id} title={rowMap[note.id]?.title ?? "Note"} readOnly={meta.readOnly} {call} onclose={() => (dialog = null)} />
  {/if}
  {#if context}
    <ContextMenu {...context} onclose={() => (context = null)} />
  {/if}
  {#if notice}
    <div class="notice" role="alert">
      <span>{notice}</span>
      <button onclick={() => (notice = "")}>OK</button>
    </div>
  {/if}
  {#if palette}
    <Palette
      {commands}
      search={(text) => (text.trim() ? call("search", text, 30) : call("notes", { limit: 20 }))}
      onnote={(r) => select(r.id, true, r.at >= 0 ? r.at : 0, r.at >= 0 ? r.length : 0)}
      onclose={() => (palette = false)}
    />
  {/if}
{:else if phase === "refused"}
  <main class="message gate" data-refusals={refusals}>
    <h1>chaoz needs storage that stays</h1>
    <p>
      chaoz keeps all your notes on this device. In a tab, your browser gives this page no storage that stays, so the browser could delete the notes, and chaoz
      would download all of them again. Install chaoz as an app, and it starts.
    </p>
    <h2>In {help.browser}</h2>
    <ol>
      {#each help.steps as step}
        <li>{step}</li>
      {/each}
    </ol>
    <button onclick={begin}>Try again</button>
    {#if refusals > 1}
      <p role="status">The browser still gives no storage that stays.</p>
    {/if}
  </main>
{:else if phase === "busy"}
  <main class="message">
    <h1>chaoz cannot open the notes</h1>
    <p>A different page of this browser keeps the notes open and does not give them back. Close the other tabs and windows of chaoz, then load this page again.</p>
    <button onclick={() => location.reload()}>Load again</button>
  </main>
{:else if phase === "error"}
  <main class="message">
    <h1>chaoz cannot open the notes</h1>
    <p>{problem}</p>
    <button onclick={() => location.reload()}>Load again</button>
  </main>
{/if}

<style>
  .window {
    display: grid;
    grid-template-columns: 220px 310px 1fr;
    height: 100%;
  }

  .notice {
    position: fixed;
    left: 50%;
    bottom: 20px;
    transform: translateX(-50%);
    max-width: min(640px, calc(100vw - 32px));
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 10px 14px;
    border-radius: 8px;
    background: var(--panel);
    border: 1px solid var(--blood-red);
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.3);
  }

  .notice button {
    border: 0;
    border-radius: 6px;
    padding: 5px 12px;
    background: var(--selected-row);
    cursor: pointer;
  }

  .message {
    max-width: 420px;
    margin: 20vh auto 0;
    padding: 0 24px;
  }

  .message h1 {
    font-size: 20px;
    font-weight: 600;
  }

  .message h2 {
    margin: 20px 0 6px;
    font-size: 15px;
    font-weight: 600;
  }

  .message ol {
    margin: 0;
    padding-left: 20px;
    font-size: 15px;
    line-height: 1.5;
  }

  .gate {
    max-width: 520px;
    margin-top: 12vh;
  }

  .message p {
    color: var(--secondary-text);
    font-size: 15px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .message button {
    margin-top: 12px;
    padding: 8px 16px;
    border: 0;
    border-radius: 6px;
    background: var(--selected-row);
    cursor: pointer;
  }

  @media (max-width: 860px) {
    .window {
      grid-template-columns: 1fr;
    }

    .window > :global(*) {
      display: none;
    }

    .window[data-part="sidebar"] > :global(.sidebar),
    .window[data-part="list"] > :global(.list),
    .window[data-part="note"] > :global(.note) {
      display: flex;
    }
  }
</style>
