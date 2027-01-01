<script>
  // The outline of a note (F058, F059, ADR-020, ADR-038): the note is the first row, its items
  // follow. Only the rows near the screen are in the page, and only the row in the edit has an
  // editor.
  //
  // Command mode, where the outline opens: an item is selected and there is no text cursor. A
  // click selects, Shift+click and a drag select more items. Return, Alt+Return and Shift+Return
  // add an item below, above and as a child, and edit it; on the title row Return adds its first
  // child. F2 and a double-click edit. Up and Down select (with Shift, more items), Left and Right
  // collapse and expand, Shift+Right and Shift+Left focus on a branch and go back, 1 to 9 collapse
  // to a depth and 0 expands all, Tab and Shift+Tab indent and outdent, Cmd+Shift+Up and Down
  // (Ctrl+Shift else) move, Space marks a task done or open, Delete moves the items to the trash,
  // Cmd+D duplicates, Cmd+Z undoes, Cmd+A selects all. The letters of LETTERS (outlinekeys.js)
  // are the commands of the app (F013).
  //
  // Edit mode: Return ends the edit; in an item that Return added, Return adds the next item, and
  // Return or Escape in such an item that is still empty removes it. Escape ends the edit.
  // Shift+Return is a new line, Alt+Return splits. Up and Down at the edge of the text go to the
  // next row, Backspace at the start merges the item into the row above, Tab and Shift+Tab indent
  // and outdent. In the title row, Tab is a tab.
  import OutlineCards from "./OutlineCards.svelte";
  import GameBuildView from "./GameBuildView.svelte";
  import { gameKind } from "./lib/gamedata.js";
  import { cardGroups, coverChange, ratingChange } from "./lib/cards.js";
  import { onMount, tick, untrack } from "svelte";
  import { createEditor, runCommand } from "./lib/editor.js";
  import { runScopeHandlers } from "@codemirror/view";
  import { deleteCharBackward } from "@codemirror/commands";
  import { rowHTML } from "./lib/rowtext.js";
  import { selectionMarkdown } from "./lib/outline.js";
  import { LETTERS, isPrefix } from "./lib/outlinekeys.js";
  import { title as titleOf } from "./lib/preview.js";
  import { addTag, removeTag, cleanTag } from "./lib/tagline.js";
  import { doneNotesShown, setDoneNotesShown, onDoneNotes, itemDoneNote } from "./lib/donenote.js";

  /// `model` is an Outline (lib/outline.js). `onchange()` runs after each change of the outline,
  /// `onfail(error)` when the store refused a command: the caller reads the outline again.
  /// `reread()` reads the outline again from the store and gives it to `reload`. `onopen(id)`
  /// opens an item as a note.
  /// `focus` is true (the command mode on the first item), "edit" (the first item in the edit),
  /// false, or `{ id, at, length }` (that item, with a match selected if `length` is not 0).
  /// `onmode({ editing, pending, hidesDone })` runs when the mode changes.
  /// `readOnly`: a note that the user can only read. `readMode`: the read mode of the note: no
  /// edit until Edit, but a tick of a task or Watched works.
  /// `game`: { inbox(), sizeOf(hash) } of the host for the view Game Builds (F124), or null.
  let { game = null, oncontext = null, attach = null, model, hide = false, reading = { fontSize: 16, lineHeight: 1.4, lineWidth: 72 }, readOnly: shared = false, readMode = false, focus: takeFocus = true, onchange = () => {}, onfail = () => {}, reread = async () => {}, onopen = () => {}, onmode = () => {} } = $props();
  let reader = $state(untrack(() => readMode));
  $effect(() => {
    reader = readMode;
  });
  /// The read mode, for a host that mounts the outline once (the Mac app).
  export function setReadMode(on) {
    reader = !!on;
  }
  // No change of the text in the read mode or in a note of a different user.
  let readOnly = $derived(shared || reader);
  // The read mode ends an edit of a row.
  $effect(() => {
    if (readOnly && untrack(() => editing)) untrack(() => navigate(editing.node));
  });

  // The mode, the letters typed so far, and Hide Done, for the status line of a host (the Mac app).
  $effect(() => onmode({ editing: !!editing, pending, hidesDone }));

  const views = ["outline", "cards", "watch", "game"];
  const viewKey = (id) => `chaoz-outline-view:${id}`;
  function savedView(id) {
    try {
      const value = localStorage.getItem(viewKey(id));
      // A note of nyx24 opens in Game Builds (F124), unless the user chose a view.
      return views.includes(value) ? value : gameKind(model.tags()) ? "game" : "outline";
    } catch {
      return "outline";
    }
  }

  let presentation = $state(untrack(() => typeof takeFocus === "object" || takeFocus === "edit" ? "outline" : savedView(model.note.id)));
  let cardsView = $state(null);
  let groups = $derived.by(() => {
    version;
    return presentation === "outline" || presentation === "game" ? [] : cardGroups(model.note, presentation);
  });

  async function selectView(value) {
    if (!views.includes(value)) return;
    navigate(current() ?? model.note);
    presentation = value;
    try {
      if (value === (gameKind(model.tags()) ? "game" : "outline")) localStorage.removeItem(viewKey(model.note.id));
      else if (value === "outline") localStorage.setItem(viewKey(model.note.id), value);
      else localStorage.setItem(viewKey(model.note.id), value);
    } catch {}
    await tick();
    if (value === "outline") scroller.focus({ preventScroll: true });
    else if (value === "game") gameView?.focus();
    else cardsView?.focus();
  }

  let gameView = $state(null);
  /// The steps of the view Game Builds: after the steps before them, then the outline again.
  async function gameRun(steps) {
    if (readOnly) return;
    await model.idle();
    await model.edit(steps);
    await reread();
    rebuild();
    onchange();
  }

  async function saveCover(id, file) {
    if (!attach || readOnly) return;
    const noteId = model.note.id;
    const bytes = new Uint8Array(await file.arrayBuffer());
    if (noteId !== model.note.id || !scroller?.isConnected || readOnly) return;
    const attachment = await attach(bytes, file);
    if (noteId !== model.note.id || !scroller?.isConnected || readOnly) return;
    const node = model.byId.get(id);
    if (!node) return;
    const hash = attachment?.mime?.startsWith("image/") ? attachment.hash :
      attachment?.markdown?.match(/^!\[[^\]\n]*\]\(att:([a-f0-9]{64})\)$/i)?.[1];
    if (!/^[a-f0-9]{64}$/i.test(hash ?? "")) throw new Error("Could not save the cover as an image.");
    const change = coverChange(node.text, hash.toLowerCase());
    const { at, delete: count, insert } = change;
    const removed = node.text.slice(at, at + count);
    pushUndo("Cover", () => [["splice", id, at, insert.length, removed]], () => [id]);
    model.save(node, [change], node.text.slice(0, at) + insert + node.text.slice(at + count));
    changed();
  }

  // A star in Cards sets the rating line of an item (F117); 0 removes it. It works in the read
  // mode, as a watch mark does, but not on a shared note.
  function saveRating(id, value) {
    if (shared) return;
    const node = model.byId.get(id);
    const change = node && ratingChange(node.text, value);
    if (!change) return;
    const { at, delete: count, insert } = change;
    const removed = node.text.slice(at, at + count);
    pushUndo("Rating", () => [["splice", id, at, insert.length, removed]], () => [id]);
    model.save(node, [change], node.text.slice(0, at) + insert + node.text.slice(at + count));
    changed();
  }

  const INDENT = 22;
  const MARGIN = 400; // pixels of rows above and below the screen
  // The line height of the text: the font size of Settings times its line height (F064).
  const LINE = () => reading.fontSize * reading.lineHeight;
  const PAD = 6; // the space of a row above and below its text
  // The mean width of a character of the text font: 7.6 pixels at 16 pixels.
  const CHAR = () => reading.fontSize * 0.475;
  const HIDE_DONE = "chaoz-outline-hide-done";
  const mac = /Mac|iPhone|iPad/.test(navigator.platform);

  let scroller = $state(null);
  let space = $state(null);
  let scrollTop = $state(0);
  let viewHeight = $state(800);
  let width = $state(700);
  /// The rows that show, their depths, and the top of each row (one more: the end).
  let rows = $state.raw([]);
  let depths = $state.raw([]);
  let tops = $state.raw(new Float64Array(1));
  /// A new value after each change of the copy that the rows draw.
  let version = $state(0);
  /// The selected items in the order of the rows, the item of the last key (`lead`), and the
  /// item where a selection with Shift starts (`anchor`).
  let selection = $state.raw([]);
  let picked = $derived(new Set(selection));
  let lead = null;
  let anchor = null;
  /// The row in the edit: { node, at, edge, x, point }, or null.
  let editing = $state.raw(null);
  /// The item that Return added and that is in the edit: Return adds the next one.
  let adding = null;
  let editor = null;
  /// The item of `editor`.
  let editorFor = null;
  /// The keys that came after a command started an edit, such as Return, and before the editor
  /// of the row was there: they go into that editor, so that no letter runs a command.
  let typedAhead = [];
  let editStarted = 0;
  /// The branch in focus (F014), or null for the whole note.
  let hoist = $state.raw(null);
  /// Done items do not show, in each outline (F016). The setting stays in the browser.
  let hidesDone = $state(localStorage.getItem(HIDE_DONE) === "1");
  /// The done notes of the items show (F091): one switch for the page, in donenote.js.
  let doneNotes = $state(doneNotesShown());
  onMount(() =>
    onDoneNotes((on) => {
      doneNotes = on;
      // The rows change their heights.
      for (const n of model.byId.values()) n.height = null;
      rebuild();
    }),
  );
  /// The note is a checklist (F074): its title has the tag #list.
  let list = $state(false);
  /// The field of a new tag shows in the title row (F075).
  let addingTag = $state(false);
  /// The letters of a command of two letters so far (F013), and when the first came.
  let pending = $state("");
  let pendingAt = 0;
  let pendingTimer = 0;
  /// The steps back of the commands (F015): a name, the steps for the store, and the items to
  /// select after them. At most 100.
  let undoStack = [];
  /// The row where a drag of the mouse started, or -1.
  let dragFrom = -1;
  /// The times of the commands for the benchmarks: { name, work, frame } in ms from the key.
  const times = [];
  /// The model that the rows show.
  let shown = untrack(() => model);

  // A new model from the caller: the note opened again. The rows show it, with the expanded
  // state of the same note.
  $effect(() => {
    const m = model;
    if (m === shown) return;
    const same = m.note.id === shown.note.id;
    if (same) m.keepState(shown);
    shown = m;
    m.onfail = onfail;
    editing = null;
    adding = null;
    hoist = same && hoist ? (m.byId.get(hoist.id) ?? null) : null;
    if (!same) {
      undoStack = [];
      presentation = savedView(m.note.id);
    }
    rebuild();
    if (takeFocus) focus();
  });

  const rowOf = (n) => rows.indexOf(n);
  const current = () => editing?.node ?? (lead && picked.has(lead) ? lead : selection[selection.length - 1]) ?? null;
  /// The items of a command: the item in the edit, or the selected items.
  const targets = () => (editing ? [editing.node] : selection.length ? selection : [current() ?? model.note]);
  /// The top row: the note, or the branch in focus.
  const top = () => hoist ?? model.note;

  /// The height of a row before it was on the screen, from the length of its text.
  function estimate(n, depth) {
    const room = Math.max(120, width - 70 - depth * INDENT);
    const line = LINE();
    if (n.estimate && n.estimate.text === n.text && n.estimate.room === room && n.estimate.line === line) return n.estimate.height;
    let lines = 0;
    for (const l of n.text.split("\n")) lines += Math.max(1, Math.ceil((l.length * CHAR()) / room));
    const height = lines * line + PAD * 2;
    n.estimate = { text: n.text, room, line, height };
    return height;
  }

  /// The rows again from the tree: after each structure command.
  function rebuild() {
    // A branch in focus that went away: the whole note again.
    if (hoist && (!model.byId.get(hoist.id) || !model.within(hoist, model.note))) hoist = null;
    // A checklist (F074): the done items show under the open ones.
    list = model.list;
    const next = model.rows({ hidesDone, hoist, doneLast: list });
    const d = new Map([[next[0].parent, -1]]);
    const nd = new Array(next.length);
    for (let i = 0; i < next.length; i++) {
      const n = next[i];
      const v = d.get(n.parent) + 1;
      nd[i] = v;
      if (n.children.length) d.set(n, v);
    }
    rows = next;
    depths = nd;
    layout();
    // The selected items that do not show any more go.
    if (selection.length) {
      const shownSet = new Set(next);
      if (selection.some((n) => !shownSet.has(n))) selection = selection.filter((n) => shownSet.has(n));
    }
    version++;
  }

  /// The tops of the rows from the heights.
  function layout() {
    const t = new Float64Array(rows.length + 1);
    for (let i = 0; i < rows.length; i++) t[i + 1] = t[i] + (rows[i].height ?? estimate(rows[i], depths[i]));
    tops = t;
  }

  /// The row at a y of the list: a binary search in the tops.
  function rowAt(y) {
    let lo = 0;
    let hi = Math.max(0, tops.length - 2);
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (tops[mid] <= y) lo = mid;
      else hi = mid - 1;
    }
    return lo;
  }

  /// The rows in the page: those near the screen, and the row in the edit.
  let slice = $derived.by(() => {
    if (!rows.length) return [];
    const a = rowAt(Math.max(0, scrollTop - MARGIN));
    const b = rowAt(scrollTop + viewHeight + MARGIN);
    const out = [];
    for (let i = a; i <= b && i < rows.length; i++) out.push(i);
    const e = editing ? rowOf(editing.node) : -1;
    if (e >= 0 && (e < a || e > b)) out.push(e);
    return out;
  });

  // After each draw: the rows get their measured heights. If a row above the screen changes, the
  // first row on the screen keeps its place.
  $effect(() => {
    slice;
    version;
    if (!scroller) return;
    measure();
  });

  // A change of the reading settings or of the hidden Markdown: each row gets a new height. The
  // title row shows the tags only with hidden Markdown (F075).
  $effect(() => {
    reading.fontSize, reading.lineHeight, reading.lineWidth, hide;
    untrack(() => {
      for (const n of rows) n.height = undefined;
      if (!scroller) return;
      layout();
      tick().then(() => scroller && measure());
    });
  });

  function measure() {
    let changed = false;
    let shift = 0;
    const first = rowAt(scrollTop);
    for (const el of scroller.querySelectorAll(".orow")) {
      const i = Number(el.dataset.i);
      const n = rows[i];
      if (!n) continue;
      const h = el.offsetHeight;
      const before = n.height ?? estimate(n, depths[i]);
      if (Math.abs(before - h) > 0.5) {
        n.height = h;
        changed = true;
        if (i < first) shift += h - before;
      }
    }
    if (!changed) return;
    layout();
    if (shift) scroller.scrollTop = scrollTop = scrollTop + shift;
  }

  /// The row shows on the screen.
  function reveal(i) {
    if (!scroller || i < 0) return;
    const top = tops[i];
    const bottom = tops[i + 1];
    if (top < scroller.scrollTop) scroller.scrollTop = top;
    else if (bottom > scroller.scrollTop + viewHeight) scroller.scrollTop = Math.min(top, bottom - viewHeight);
    scrollTop = scroller.scrollTop;
  }

  // ---------- selection ----------

  /// Selects the items, in the order of the rows. `to` is the item of the last key.
  function pick(nodes, to = nodes[nodes.length - 1], from = to) {
    // The places of the rows once, not a search for each item: a selection can have all rows.
    const at = new Map();
    if (nodes.length > 1) rows.forEach((r, i) => at.set(r, i));
    else if (nodes.length === 1) at.set(nodes[0], rowOf(nodes[0]));
    selection = nodes.filter((n) => at.get(n) >= 0).sort((a, b) => at.get(a) - at.get(b));
    lead = to ?? null;
    anchor = from ?? null;
    reveal(rowOf(lead));
  }

  /// The rows from the anchor to the row `i`.
  function extendTo(i) {
    const a = Math.max(0, rowOf(anchor ?? lead ?? rows[0]));
    pick(rows.slice(Math.min(a, i), Math.max(a, i) + 1), rows[i], rows[a]);
  }

  /// Down or Up: the next item; with `extend`, more items.
  function moveSelection(by, extend) {
    const r = Math.max(0, Math.min(rows.length - 1, rowOf(current() ?? rows[0]) + by));
    if (extend) extendTo(r);
    else pick([rows[r]]);
  }

  // ---------- modes ----------

  /// The command mode, with the item selected.
  function navigate(n) {
    adding = null;
    editing = null;
    pending = "";
    pick(rowOf(n) >= 0 ? [n] : []);
    lead = anchor = n;
    scroller?.focus({ preventScroll: true });
  }

  /// The row of the item shows: its parents expand, and a branch in focus that does not hold it ends.
  function uncover(n) {
    let opened = false;
    for (let p = n.parent; p && p !== model.container; p = p.parent) if (!p.expanded) (p.expanded = true), (opened = true);
    // An item that does not show: outside the branch in focus, or done while done items hide.
    if (hoist && n !== hoist && !model.within(n, hoist)) (hoist = null), (opened = true);
    if (opened) rebuild();
  }

  /// The cursor goes into the row of the item, which shows: at an offset, at an edge of the text
  /// at x, or at a point of the screen.
  function edit(n, where = {}) {
    if (readOnly) return navigate(n);
    uncover(n);
    selection = [];
    lead = anchor = n;
    reveal(rowOf(n));
    typedAhead = [];
    editStarted = performance.now();
    editing = { node: n, ...where };
  }

  /// The keys typed before the editor of the row was there: letters, Backspace, and Escape.
  function replay(view, keys) {
    for (const k of keys) {
      if (k === "Backspace") deleteCharBackward(view);
      else if (k === "Escape") return runScopeHandlers(view, new KeyboardEvent("keydown", { key: "Escape", bubbles: true }), "editor");
      else view.dispatch(view.state.replaceSelection(k), { userEvent: "input.type", scrollIntoView: true });
    }
  }
  /// The action of the text of the row in the edit: its editor, from its start to its end.
  function rowEditor(host, e) {
    const n = e.node;
    const at = e.at ?? n.text.length;
    const mine = createEditor({
      parent: host,
      text: n.text,
      at: Math.min(at, n.text.length),
      length: Math.max(0, Math.min(e.length ?? 0, n.text.length - Math.min(at, n.text.length))),
      hide,
      label: n === model.note ? "Title of the outline" : "Item",
      keys: editKeys(n),
      onchange: (changes) => {
        model.save(n, changes, mine.text());
        onchange();
        // The tag #list came or went: the order of the rows changes.
        if (n === model.note && model.list !== list) rebuild();
        // A row with more lines of text: the rows below move.
        queueMicrotask(() => {
          const h = host.closest(".orow")?.offsetHeight;
          if (h && Math.abs((n.height ?? 0) - h) > 0.5) {
            n.height = h;
            layout();
          }
        });
      },
    });
    editor = mine;
    editorFor = n;
    mine.focus();
    if (typedAhead.length) replay(mine.view, typedAhead.splice(0));
    // A point of a click, or an edge at x from an arrow key: after the layout of the editor.
    if (e.point || e.edge) {
      mine.view.requestMeasure({
        read(v) {
          const box = v.contentDOM.getBoundingClientRect();
          const p = e.point ?? { x: box.left + (e.x ?? 0), y: e.edge === "top" ? box.top + 4 : box.bottom - 4 };
          return v.posAtCoords(p, false);
        },
        write(pos, v) {
          if (pos != null) queueMicrotask(() => v.dispatch({ selection: { anchor: pos } }));
        },
      });
    }
    return {
      // The same row again after a command, such as indent: its row moved in the page, which
      // takes the focus away.
      update(next) {
        tick().then(() => {
          if (editor !== mine) return;
          mine.focus();
          if (next.at != null) mine.view.dispatch({ selection: { anchor: Math.min(next.at, mine.view.state.doc.length) } });
        });
      },
      destroy() {
        mine.destroy();
        if (editor === mine) editor = editorFor = null;
      },
    };
  }

  /// The caret of the row in the edit.
  const caretOf = () => editor?.view.state.selection.main.head ?? 0;

  /// True if the cursor is on the first (or the last) line of the text as it shows.
  function atEdge(view, down) {
    const sel = view.state.selection.main;
    if (!sel.empty) return false;
    const next = view.moveVertically(sel, down);
    if (next.head === sel.head) return true;
    const a = view.coordsAtPos(sel.head);
    const b = view.coordsAtPos(next.head);
    return !!a && !!b && Math.abs(a.top - b.top) < 1;
  }

  /// The keys of the row in the edit (ADR-020).
  function editKeys(n) {
    const isNote = () => n === model.note;
    const command = (name, f) => (view) => {
      timed(name, f);
      return true;
    };
    return [
      {
        key: "Enter",
        run: command("return", () => {
          if (n === adding) {
            if (!n.text) return removeAdded(n);
            return startAdding("below", n);
          }
          navigate(n);
        }),
      },
      { key: "Shift-Enter", run: (v) => (v.dispatch(v.state.replaceSelection("\n"), { scrollIntoView: true }), true) },
      { key: "Alt-Enter", run: (v) => !isNote() && command("split", () => split(n, caretOf()))(v) },
      {
        key: "Escape",
        run: command("escape", () => (n === adding && !n.text ? removeAdded(n) : navigate(n))),
      },
      { key: "Tab", run: (v) => (isNote() ? (v.dispatch(v.state.replaceSelection("\t")), true) : command("indent", () => indent([n], caretOf()))(v)) },
      { key: "Shift-Tab", run: (v) => isNote() || command("outdent", () => outdent([n], caretOf()))(v) },
      { key: "ArrowUp", run: (v) => atEdge(v, false) && leave(v, n, -1) },
      { key: "ArrowDown", run: (v) => atEdge(v, true) && leave(v, n, 1) },
      {
        key: "Backspace",
        run: (v) => {
          const sel = v.state.selection.main;
          if (isNote() || !sel.empty || sel.head !== 0) return false;
          const r = rowOf(n);
          if (r <= 0) return false;
          return command("merge", () => merge(n, rows[r - 1]))(v);
        },
      },
      { key: "Mod-Shift-Enter", run: (v) => isNote() || command("done note", () => doneNote(n))(v) },
      { key: "Mod-Shift-ArrowUp", run: (v) => isNote() || command("move up", () => step(n, false, caretOf()))(v) },
      { key: "Mod-Shift-ArrowDown", run: (v) => isNote() || command("move down", () => step(n, true, caretOf()))(v) },
    ];
  }

  /// Up or Down at the edge of a row: the cursor goes into the next row at the same x.
  function leave(view, n, by) {
    const r = rowOf(n) + by;
    if (r < 0 || r >= rows.length) return false;
    const c = view.coordsAtPos(view.state.selection.main.head);
    const x = c ? c.left - view.contentDOM.getBoundingClientRect().left : 0;
    timed("arrow to the next item", () => {
      adding = null;
      edit(rows[r], { edge: by < 0 ? "bottom" : "top", x });
    });
    return true;
  }

  // ---------- commands ----------

  /// Runs a command and keeps its time from the key to the frame. The copy changes at once,
  /// and the store gets the steps behind it (ADR-038).
  async function timed(name, f) {
    const start = performance.now();
    await f();
    await tick();
    // The layout that the frame needs, now, so that its time counts.
    scroller?.getBoundingClientRect();
    const work = performance.now() - start;
    requestAnimationFrame(() => {
      const c = new MessageChannel();
      c.port1.onmessage = () => {
        times.push({ name, work, frame: performance.now() - start });
        if (times.length > 2000) times.splice(0, 1000);
      };
      c.port2.postMessage(0);
    });
  }

  /// A change of the tree: the rows again, and the caller hears of it.
  function changed() {
    rebuild();
    onchange();
  }

  /// After a command the cursor stays in place, or the items stay selected.
  function refocus(nodes, caret) {
    if (caret != null && nodes[0]) {
      // A new editor in the row at its new place.
      editing = null;
      edit(nodes[0], { at: caret });
    } else {
      pick(nodes, nodes[nodes.length - 1], nodes[0]);
      scroller?.focus({ preventScroll: true });
    }
  }

  // ---------- undo (F015) ----------

  /// Keeps a step back: `steps()` gives the steps for the store, `select()` the items to select
  /// after them. Both run at the undo, when the new items have their ids.
  function pushUndo(name, steps, select) {
    undoStack.push({ name, steps, select });
    if (undoStack.length > 100) undoStack.shift();
  }

  /// The places of the items now, to move them back: the parent and the item above.
  function undoPlaces(name, nodes) {
    const places = nodes.filter((n) => n !== model.note).map((n) => ({ n, parent: n.parent, above: n.previous }));
    pushUndo(
      name,
      () => places.map((p) => (p.above ? ["move", p.n.id, "after", p.above.id] : ["move", p.n.id, "first", p.parent.id])),
      () => places.map((p) => p.n.id),
    );
  }

  /// The last command goes back in the store, and the outline reads the store again.
  async function undo() {
    const step = undoStack.pop();
    if (!step || readOnly) return;
    editing = null;
    adding = null;
    await model.idle();
    const keep = step.select();
    await model.send(step.steps);
    await reread();
    const back = keep.map((id) => model.byId.get(id)).filter(Boolean);
    for (const n of back) for (let p = n.parent; p && p !== model.container; p = p.parent) p.expanded = true;
    rebuild();
    if (back.length) pick(back, back[back.length - 1], back[0]);
    scroller?.focus({ preventScroll: true });
    onchange();
  }

  // ---------- structure commands ----------

  /// A new empty item, with the cursor in it. Next to the branch in focus, it is a child.
  function add(place, n) {
    if (readOnly) return null;
    if (n && n === hoist) place = "child";
    const created = model.add(place, n, list ? "open" : "");
    const back = created.previous ?? created.parent;
    pushUndo("Add", () => [["trash", created.id]], () => [back.id]);
    editing = null;
    changed();
    edit(created, { at: 0 });
    return created;
  }

  /// Adds an item and edits it; Return in it adds the next one.
  function startAdding(place, n) {
    adding = add(place, n);
  }

  /// An empty item that Return added goes away; the row above it is selected.
  function removeAdded(n) {
    const r = rowOf(n);
    adding = null;
    editing = null;
    model.remove([n]);
    changed();
    navigate(rows[Math.max(0, r - 1)] ?? model.note);
  }

  function split(n, caret) {
    if (readOnly) return;
    const created = model.split(n, caret, undefined, list ? "open" : "");
    editing = null;
    changed();
    edit(created, { at: 0 });
  }

  function merge(n, target) {
    if (readOnly) return;
    const caret = model.merge(n, target);
    editing = null;
    changed();
    edit(target, { at: caret });
  }

  function indent(nodes, caret = null) {
    if (readOnly) return;
    undoPlaces("Indent", nodes);
    model.indent(nodes);
    changed();
    refocus(nodes, caret);
  }

  function outdent(nodes, caret = null) {
    if (readOnly) return;
    undoPlaces("Outdent", nodes);
    model.outdent(nodes);
    changed();
    refocus(nodes, caret);
  }

  /// One step up or down, also into the parent above or below.
  function step(n, down, caret = null) {
    if (readOnly || n === top()) return;
    undoPlaces("Move", [n]);
    if (!model.step(n, down)) return void undoStack.pop();
    changed();
    refocus([n], caret);
  }

  /// To the top or the end of its level.
  function moveToEdge(n, down) {
    if (readOnly || n === top()) return;
    undoPlaces("Move", [n]);
    if (!model.moveToEdge(n, down)) return void undoStack.pop();
    changed();
    refocus([n], null);
  }

  /// Delete: the items and their branches go to the trash.
  function trash(nodes) {
    if (readOnly) return;
    nodes = nodes.filter((n) => n !== top());
    const r = rowOf(nodes[0]);
    const gone = model.remove(nodes);
    if (!gone.length) return;
    pushUndo("Delete", () => [...gone].reverse().map((n) => ["restore", n.id]), () => gone.map((n) => n.id));
    editing = null;
    changed();
    navigate(rows[Math.min(r, rows.length - 1)] ?? model.note);
  }

  /// Duplicate: a copy of the items with their branches, below each.
  function duplicate(nodes) {
    if (readOnly) return;
    const made = model.duplicate(nodes.filter((n) => n !== top()));
    if (!made.length) return;
    pushUndo("Duplicate", () => made.map((n) => ["trash", n.id]), () => nodes.map((n) => n.id));
    editing = null;
    changed();
    pick(made, made[made.length - 1], made[0]);
  }

  /// The task state of the items, with a step back.
  function setState(nodes, state) {
    nodes = nodes.filter((n) => n !== model.note);
    if (shared || !nodes.length) return;
    const old = nodes.map((n) => [n, n.state]);
    pushUndo("Task state", () => old.map(([n, s]) => ["state", n.id, s]), () => old.map(([n]) => n.id));
    model.setState(nodes, state);
    // A box changes the width of the text: measure the row again.
    for (const n of nodes) n.height = null;
    const r = rowOf(nodes[0]);
    const mine = !editing && nodes.includes(current());
    changed();
    // In a checklist the item moves to the other part of its level: the selection stays at
    // the place, on the next item to tick.
    if (list && mine && nodes.length === 1 && rowOf(nodes[0]) >= 0 && rowOf(nodes[0]) !== r) navigate(rows[Math.min(r, rows.length - 1)]);
    // A done item that hides gives its place to the row there.
    if (rowOf(nodes[0]) < 0 && !editing) navigate(rows[Math.min(r, rows.length - 1)] ?? model.note);
  }

  /// Space, Cmd+Return, or a click on the box: a done item opens again, any other item is done.
  /// A plain item becomes a done task.
  function toggleDone(nodes) {
    nodes = nodes.filter((n) => n !== model.note);
    setState(nodes, nodes.some((n) => n.state !== "done") ? "done" : "open");
  }

  /// Shift+Space, Cmd+Shift+Return or Ctrl+Shift+Return (F091): the item is done, and the
  /// cursor goes to the end of its done note, a new one with the date and time.
  function doneNote(n) {
    if (readOnly || !n || n === model.note) return;
    if (n.state !== "done") setState([n], "done");
    if (editing?.node === n && editor) {
      const v = editor.view;
      const { add, at } = itemDoneNote(v.state.doc.toString());
      v.dispatch({ changes: add ? { from: v.state.doc.length, insert: add } : undefined, selection: { anchor: at }, scrollIntoView: true, userEvent: "input" });
      v.focus();
      return;
    }
    const { add, at } = itemDoneNote(n.text);
    if (add) {
      edit(n, { at: n.text.length });
      typedAhead.push(add);
    } else edit(n, { at });
  }

  /// Alt+T or t t: the items become tasks, or plain items again.
  function toggleTask(nodes) {
    if (readOnly) return;
    nodes = nodes.filter((n) => n !== model.note);
    setState(nodes, nodes.some((n) => !n.state) ? "open" : "");
  }

  /// A change of the tag line of the note (F075), with a step back.
  function changeTags(change) {
    if (readOnly || !change) return;
    const note = model.note;
    pushUndo("Tag", () => [["splice", note.id, change.at, change.insert.length, change.removed]], () => [note.id]);
    model.changeNote([change]);
    changed();
  }

  /// The tag that the user typed in the field of the title row goes to the tag line.
  function tagKey(e) {
    e.stopPropagation();
    if (e.key === "Escape") {
      e.preventDefault();
      addingTag = false;
      scroller?.focus({ preventScroll: true });
    } else if (e.key === "Enter") {
      e.preventDefault();
      const tag = cleanTag(e.currentTarget.value);
      addingTag = false;
      if (tag) changeTags(addTag(model.noteText, tag));
      scroller?.focus({ preventScroll: true });
    }
  }

  const focusNow = (el) => el.focus();

  /// Uncheck All (F074): each done item is open again, for the next use of a checklist.
  function uncheckAll() {
    setState(model.items().filter((n) => n.state === "done"), "open");
  }

  /// Make Checklist (F074): the title gets the tag #list and each plain item becomes an open
  /// task. On a checklist, the tag goes, and the items stay tasks.
  function toggleList() {
    if (readOnly) return;
    const on = !model.list;
    const plain = on ? model.items().filter((n) => !n.state) : [];
    const changes = model.setList(on);
    if (!changes.length && !plain.length) return;
    const note = model.note;
    pushUndo(
      "Checklist",
      () => [...[...changes].reverse().map((c) => ["splice", note.id, c.at, c.insert.length, c.removed ?? ""]), ...plain.map((n) => ["state", n.id, ""])],
      () => [note.id],
    );
    if (plain.length) model.setState(plain, "open");
    for (const n of [note, ...plain]) n.height = null;
    editing = null;
    changed();
  }

  /// Paste (F017): the lines of the text become items below the selected item, with the
  /// hierarchy of their indentation.
  function pasteText(text) {
    if (readOnly || !text?.trim()) return [];
    const target = editing ? null : current();
    const made = model.paste(text, target === model.note ? null : target);
    if (!made.length) return [];
    const tops = made.filter((m) => !made.includes(m.parent));
    pushUndo("Paste", () => tops.map((n) => ["trash", n.id]), () => (target ? [target.id] : []));
    editing = null;
    changed();
    pick(tops, tops[tops.length - 1], tops[0]);
    scroller?.focus({ preventScroll: true });
    return made;
  }

  /// The selected items as a Markdown list, with two spaces for each level.
  const copyText = () => selectionMarkdown(targets().filter((n) => n !== model.note), (n) => model.depth(n));

  // ---------- views ----------

  function toggle(n) {
    if (!n.children.length) return;
    n.expanded = !n.expanded;
    rebuild();
    // A selected item in the branch that closed gives its place to the item of the branch.
    if (!selection.length) pick([n]);
  }

  /// Left: collapse the item, or select its parent.
  function collapseOrParent() {
    const n = current();
    if (!n) return;
    if (n.children.length && n.expanded) toggle(n);
    else if (n.parent && rowOf(n.parent) >= 0) pick([n.parent]);
  }

  /// Right: expand the item.
  function expand() {
    const n = current();
    if (n && n.children.length && !n.expanded) toggle(n);
  }

  /// Only the items down to `depth` below the top row show; 1 shows its children.
  function collapseTo(depth) {
    const selected = selection;
    const walk = (n, d) => {
      for (const c of n.children) {
        c.expanded = d < depth - 1;
        walk(c, d + 1);
      }
    };
    top().expanded = true;
    walk(top(), 0);
    rebuild();
    // A selected item that is hidden now gives its place to the parent that shows.
    const shownOf = (n) => {
      while (n && rowOf(n) < 0) n = n.parent;
      return n;
    };
    const next = [...new Set(selected.map(shownOf).filter(Boolean))];
    if (next.length) pick(next);
  }

  function expandAll() {
    const walk = (n) => n.children.forEach((c) => ((c.expanded = true), walk(c)));
    top().expanded = true;
    walk(top());
    rebuild();
  }

  /// Focus on a branch (F014): only the item and its items show, with the path to it over them.
  function focusBranch() {
    const n = current();
    if (!n || n === model.note || n === hoist) return;
    n.expanded = true;
    hoist = n;
    editing = null;
    rebuild();
    scroller.scrollTop = scrollTop = 0;
    navigate(n.children.find((c) => rowOf(c) >= 0) ?? n);
  }

  /// One level back: the parent of the branch is in focus, or the whole note.
  function focusParent(to = hoist?.parent) {
    const h = hoist;
    if (!h) return;
    hoist = !to || to === model.note ? null : to;
    editing = null;
    rebuild();
    navigate(h);
  }

  /// Done items hide in each outline, or show again; the setting stays in the browser.
  function toggleHideDone() {
    const keep = current();
    hidesDone = !hidesDone;
    localStorage.setItem(HIDE_DONE, hidesDone ? "1" : "0");
    rebuild();
    let n = keep;
    while (n && rowOf(n) < 0) n = n.previous ?? n.parent;
    if (n && !editing) pick([n]);
  }

  /// Open as Note (g o): the item opens as a note, when the store has it.
  async function openAsNote() {
    const n = current();
    if (!n || n === model.note) return;
    await model.idle();
    if (n.id) onopen(n.id);
  }

  /// Runs a command of the command mode by its name (outlinekeys.js).
  function runNamed(name) {
    const n = current() ?? model.note;
    const all = targets();
    const commands = {
      down: () => moveSelection(1, false),
      up: () => moveSelection(-1, false),
      extendDown: () => moveSelection(1, true),
      extendUp: () => moveSelection(-1, true),
      collapseOrParent,
      expand,
      first: () => rows.length && pick([rows[0]]),
      last: () => rows.length && pick([rows[rows.length - 1]]),
      openAsNote,
      editStart: () => edit(n, { at: 0 }),
      editEnd: () => edit(n),
      addBelow: () => startAdding("below", n),
      addAbove: () => startAdding("above", n),
      addChild: () => startAdding("child", n),
      trash: () => trash(all),
      copy: () => navigator.clipboard?.writeText(copyText()),
      indent: () => indent(all),
      outdent: () => outdent(all),
      task: () => toggleTask(all),
      done: () => toggleDone(all),
      moveDown: () => step(n, true),
      moveUp: () => step(n, false),
      moveToTop: () => moveToEdge(n, false),
      moveToEnd: () => moveToEdge(n, true),
      collapse: () => n.expanded && toggle(n),
      expandBranch: () => !n.expanded && toggle(n),
      collapseAll: () => collapseTo(1),
      depth2: () => collapseTo(2),
      depth3: () => collapseTo(3),
      expandAll,
      hideDone: toggleHideDone,
      doneNote: () => doneNote(n),
      doneNotes: () => setDoneNotesShown(!doneNotesShown()),
      checklist: toggleList,
      uncheckAll,
      focusBranch,
      focusParent: () => focusParent(),
      undo,
      duplicate: () => duplicate(all),
      paste: () => navigator.clipboard?.readText().then(pasteText, () => {}),
      selectAll: () => pick([...rows], rows[rows.length - 1], rows[0]),
    };
    return commands[name]?.();
  }

  /// A letter of the command mode: it runs a command, or waits for the next letter of a
  /// family. A wait longer than 1.5 s starts again.
  function letter(c) {
    if (pending && performance.now() - pendingAt > 1500) pending = "";
    let keys = pending + c;
    if (!LETTERS[keys] && !isPrefix(keys)) keys = c;
    clearTimeout(pendingTimer);
    if (LETTERS[keys]) {
      pending = "";
      timed(LETTERS[keys], () => runNamed(LETTERS[keys]));
      return true;
    }
    if (isPrefix(keys)) {
      pending = keys;
      pendingAt = performance.now();
      // The foot does not show the letters after the wait is over.
      pendingTimer = setTimeout(() => (pending = ""), 1500);
      return true;
    }
    pending = "";
    return false;
  }

  /// The keys of the command mode.
  function key(e) {
    if (e.target !== scroller) return;
    // An edit started and its editor is not there yet: the key waits for it, at most a second.
    if (editing && editorFor !== editing.node && performance.now() - editStarted < 1000) {
      const plain = !e.metaKey && !e.ctrlKey && !e.altKey;
      if (plain && (e.key.length === 1 || e.key === "Backspace" || e.key === "Escape")) {
        e.preventDefault();
        typedAhead.push(e.key);
        return;
      }
    }
    const mod = mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
    const n = current() ?? model.note;
    const run = (name, f) => {
      e.preventDefault();
      pending = "";
      timed(name, f);
    };
    switch (e.key) {
      case "ArrowDown":
      case "ArrowUp": {
        const down = e.key === "ArrowDown";
        if (mod && e.shiftKey) return run(down ? "move down" : "move up", () => step(n, down));
        if (mod || e.altKey) return;
        return run("select", () => moveSelection(down ? 1 : -1, e.shiftKey));
      }
      case "ArrowLeft":
      case "ArrowRight": {
        const right = e.key === "ArrowRight";
        if (mod || e.altKey) return;
        if (e.shiftKey) return run(right ? "focus on the branch" : "focus on the parent", () => (right ? focusBranch() : focusParent()));
        return run(right ? "expand" : "collapse", () => (right ? expand() : collapseOrParent()));
      }
      case "Enter":
        if (mod || e.ctrlKey || e.metaKey) return;
        return run("add", () => startAdding(e.shiftKey ? "child" : e.altKey ? "above" : "below", n));
      case "Tab":
        if (mod || e.altKey) return;
        return run(e.shiftKey ? "outdent" : "indent", () => (e.shiftKey ? outdent(targets()) : indent(targets())));
      case "F2":
        e.preventDefault();
        return edit(n);
      case " ":
        if (e.shiftKey && !mod && !e.altKey) return run("done note", () => doneNote(n));
        if (mod || e.altKey || e.shiftKey) return;
        return run("done", () => toggleDone(targets()));
      case "Delete":
      case "Backspace":
        if (mod || e.altKey || e.shiftKey) return;
        return run("delete", () => trash(targets()));
      case "Escape":
        if (pending) {
          e.preventDefault();
          pending = "";
        }
        return;
    }
    if (mod && !e.shiftKey && !e.altKey) {
      const name = { a: "selectAll", d: "duplicate", z: "undo" }[e.key.toLowerCase()];
      if (name) run(name, () => runNamed(name));
      return;
    }
    if (mod || e.ctrlKey || e.metaKey || e.altKey || e.key.length !== 1) return;
    // 1 to 9 collapse to a depth, 0 expands all.
    if (!pending && e.key >= "0" && e.key <= "9") return run(e.key === "0" ? "expand all" : `collapse to depth ${e.key}`, () => (e.key === "0" ? expandAll() : collapseTo(Number(e.key))));
    if (letter(e.key)) e.preventDefault();
  }

  function mouseDown(e, n) {
    if (editing?.node === n || e.button !== 0) return;
    e.preventDefault();
    if (e.shiftKey && (anchor ?? lead)) {
      editing = null;
      extendTo(rowOf(n));
      scroller?.focus({ preventScroll: true });
      return;
    }
    navigate(n);
    dragFrom = rowOf(n);
  }

  /// A drag across rows selects whole items.
  function mouseMove(e) {
    if (dragFrom < 0 || !(e.buttons & 1)) return;
    const i = Math.min(rows.length - 1, rowAt(e.clientY - space.getBoundingClientRect().top));
    if (i === rowOf(lead)) return;
    anchor = rows[dragFrom];
    extendTo(i);
  }

  function doubleClick(e, n) {
    if (editing?.node === n) return;
    e.preventDefault();
    adding = null;
    edit(n, { point: { x: e.clientX, y: e.clientY } });
  }

  /// The path to the branch in focus, from the note: each item over it.
  let path = $derived.by(() => {
    version;
    const out = [];
    for (let p = hoist?.parent; p && p !== model.container; p = p.parent) out.unshift(p);
    return out;
  });

  // ---------- find in the note (F085) ----------

  /// The find bar: the text to find, its matches in the order of the outline, and the current
  /// match. Null when the bar is closed.
  let finder = $state.raw(null);
  let findInput = $state(null);
  let found = $derived(new Set(finder?.matches.map((m) => m.node) ?? []));
  let currentFound = $derived(finder?.matches[finder.index]?.node ?? null);

  /// Each match of `query` in the title and the items, case ignored: { node, at, length }, with
  /// `at` in UTF-16 units of the text of the item. Done items that hide do not count.
  function matchesOf(query) {
    const q = query.toLowerCase();
    const out = [];
    if (!q) return out;
    const visit = (n) => {
      if (n !== model.note && hidesDone && n.state === "done") return;
      const t = n.text.toLowerCase();
      for (let at = t.indexOf(q); at >= 0; at = t.indexOf(q, at + q.length)) out.push({ node: n, at, length: q.length });
      n.children.forEach(visit);
    };
    visit(model.note);
    return out;
  }

  /// The match `i` shows and its row is selected. The focus stays in the find bar.
  function goToMatch(i) {
    const m = finder.matches[i];
    finder = { ...finder, index: i };
    if (!m) return;
    if (m.node !== model.note) uncover(m.node);
    editing = null;
    pick([m.node]);
    lead = anchor = m.node;
    reveal(rowOf(m.node));
  }

  function setQuery(query) {
    finder = { query, matches: matchesOf(query), index: 0 };
    if (finder.matches.length) goToMatch(0);
  }

  /// The next (1) or the previous (-1) match. The matches come again: the outline can have changed.
  function stepMatch(d) {
    if (!finder) return;
    const matches = matchesOf(finder.query);
    if (!matches.length) return (finder = { ...finder, matches, index: 0 });
    const index = finder.matches.length === matches.length ? finder.index : Math.min(finder.index, matches.length - 1);
    finder = { ...finder, matches, index };
    goToMatch((index + d + matches.length) % matches.length);
  }

  /// Closes the find bar. With `editMatch`, the row of the current match goes into the edit with
  /// the match selected; else the outline takes the focus.
  function closeFind(editMatch) {
    const m = finder?.matches[finder.index];
    finder = null;
    if (editMatch && m && rowOf(m.node) >= 0) {
      if (readOnly || m.node === model.note) navigate(m.node);
      else edit(m.node, { at: m.at, length: m.length });
    } else scroller?.focus({ preventScroll: true });
  }

  function findKey(e) {
    e.stopPropagation();
    if (e.key === "Enter") {
      e.preventDefault();
      stepMatch(e.shiftKey ? -1 : 1);
    } else if (e.key === "Escape") {
      e.preventDefault();
      closeFind(true);
    }
  }

  // ---------- for the caller ----------

  /// Find in the note: "show" opens the find bar with the selected text of the row in the edit,
  /// "next" and "previous" go to a match, "close" closes the bar.
  export async function find(action = "show") {
    if (action === "close") return closeFind(false);
    if (presentation !== "outline") {
      presentation = "outline";
      await tick();
    }
    if (finder && (action === "next" || action === "previous")) return stepMatch(action === "next" ? 1 : -1);
    const st = editor?.view.state;
    const chosen = st ? st.sliceDoc(st.selection.main.from, st.selection.main.to) : "";
    const query = chosen && !chosen.includes("\n") ? chosen : (finder?.query ?? "");
    finder = { query, matches: matchesOf(query), index: 0 };
    await tick();
    findInput?.focus();
    findInput?.select();
  }

  /// The command mode with the first item selected, or the title row if there are no items.
  export function focus() {
    if (presentation === "game") return gameView?.focus();
    if (presentation !== "outline") return cardsView?.focus();
    rebuild();
    navigate(rows[1] ?? rows[0]);
  }

  /// The item `id` shows and is selected; with `length`, its row is in the edit with the text
  /// from `at` selected, for a match of a search.
  export function show(id, at = 0, length = 0) {
    const n = model.byId.get(id);
    if (!n) return focus();
    if (length > 0 && !readOnly) return edit(n, { at, length });
    uncover(n);
    navigate(n);
  }

  /// A new copy of the outline from the store, for a change of a different tab or device. The
  /// expanded state, the branch in focus, the selection, and the edit stay.
  export function reload(next) {
    const sel = selection.map((n) => n.id);
    const leadId = lead?.id;
    const edited = editing ? { id: editing.node.id, at: caretOf() } : null;
    next.keepState(model);
    hoist = hoist ? (next.byId.get(hoist.id) ?? null) : null;
    model = next;
    shown = next;
    model.onfail = onfail;
    editing = null;
    rebuild();
    const back = sel.map((id) => model.byId.get(id)).filter((n) => n && rowOf(n) >= 0);
    selection = back;
    lead = model.byId.get(leadId) ?? back[back.length - 1] ?? null;
    if (edited && model.byId.get(edited.id)) edit(model.byId.get(edited.id), { at: edited.at });
  }

  /// A command of the editor, such as bold, in the row in the edit. A task and its done state
  /// are the state of the items (F016), in both modes.
  export function command(name) {
    if (presentation !== "outline") return false;
    if (name === "task") return timed("task", () => toggleTask(targets()));
    if (name === "toggleDone") return timed("done", () => toggleDone(targets()));
    if (name === "doneNote") return timed("done note", () => doneNote(editing?.node ?? current()));
    return editor && runCommand(editor.view, name);
  }

  /// Runs a command of the outline by its name, for the palette.
  export function run(name) {
    if (presentation !== "outline" && name !== "undo") return false;
    if (!editing) scroller?.focus({ preventScroll: true });
    return timed(name, () => runNamed(name));
  }

  export const hidingDone = () => hidesDone;
  /// The text of the row in the edit, for the tests.
  export const editorView = () => editor?.view ?? null;
  export const takeTimes = () => times.splice(0);
  /// The outline as indented lines, the mode, and the selection, for the tests.
  export function snapshot() {
    const lines = [];
    const walk = (n, d) => n.children.forEach((c) => (lines.push(`${"  ".repeat(d)}${c.state ? `[${c.state}] ` : ""}${c.text}`), walk(c, d + 1)));
    walk(model.note, 0);
    return {
      title: model.note.text,
      lines,
      selected: selection.map((n) => n.text),
      editing: editing ? (editing.node === model.note ? "title" : editing.node.text) : null,
      drawn: scroller?.querySelectorAll(".orow").length ?? 0,
      rows: rows.length,
      shown: rows.map((n) => n.text),
      hoist: hoist?.text ?? null,
      pending,
      hidesDone,
      list,
      undo: undoStack.length,
    };
  }

  onMount(() => {
    const ro = new ResizeObserver(() => {
      viewHeight = scroller.clientHeight;
      if (Math.abs(width - scroller.clientWidth) > 1) {
        width = scroller.clientWidth;
        for (const n of rows) n.height = null;
        layout();
      }
    });
    ro.observe(scroller);
    model.onfail = onfail;
    viewHeight = scroller.clientHeight;
    width = scroller.clientWidth;
    rebuild();
    if (presentation !== "outline") {
      if (takeFocus) focus();
    } else if (takeFocus?.id) show(takeFocus.id, takeFocus.at, takeFocus.length);
    else if (takeFocus === "edit" && model.note.children[0]) edit(model.note.children[0], { at: 0 });
    else if (takeFocus) focus();
    else pick([rows[1] ?? rows[0]]);
    const up = () => (dragFrom = -1);
    // Cmd+C and Cmd+V in the command mode copy the items and paste lines as items (F060).
    // Firefox gives these events of a list with the focus to the document, not to the list.
    const mine = () => document.activeElement === scroller;
    const copy = (e) => {
      if (!mine()) return;
      e.preventDefault();
      e.clipboardData.setData("text/plain", copyText());
    };
    const paste = (e) => {
      if (!mine()) return;
      e.preventDefault();
      timed("paste", () => pasteText(e.clipboardData.getData("text/plain")));
    };
    addEventListener("mouseup", up);
    document.addEventListener("copy", copy);
    document.addEventListener("paste", paste);
    return () => {
      ro.disconnect();
      removeEventListener("mouseup", up);
      document.removeEventListener("copy", copy);
      document.removeEventListener("paste", paste);
    };
  });
</script>

<div class="outline-box">
  <div class="presentation-bar">
    <label>View
      <select aria-label="View" value={presentation} onchange={(event) => selectView(event.currentTarget.value)}>
        <option value="outline">Outline</option>
        <option value="cards">Cards</option>
        <option value="watch">Watch Tracker</option>
        <option value="game">Game Builds</option>
      </select>
    </label>
  </div>
  {#if presentation === "game"}
    <GameBuildView bind:this={gameView} {model} {version} title={titleOf(model.note.text) || "Untitled"} {readOnly} run={gameRun} inbox={game?.inbox ?? null} sizeOf={game?.sizeOf ?? null} fetchImages={game?.fetchImages ?? null} />
  {:else if presentation !== "outline"}
    <OutlineCards bind:this={cardsView} title={titleOf(model.note.text) || "Untitled"} {groups} {readOnly} canToggle={!shared} {attach} ontoggle={(item) => toggleDone([item])} oncover={saveCover} onrate={saveRating} />
  {/if}
  <div class="outline-box" hidden={presentation !== "outline"}>
  {#if hoist}
    <nav class="path" aria-label="The path to the branch in focus">
      {#each path as p (p.key)}
        <button onclick={() => focusParent(p)}>{titleOf(p.text) || "Untitled"}</button>
        <span aria-hidden="true">›</span>
      {/each}
    </nav>
  {/if}
  {#if finder}
    <div class="findbar" role="search" aria-label="Find in the note">
      <input bind:this={findInput} type="search" placeholder="Find in the note" aria-label="Find in the note" autocomplete="off" spellcheck="false" value={finder.query} oninput={(e) => setQuery(e.currentTarget.value)} onkeydown={findKey} />
      <span class="count" role="status">{finder.query ? (finder.matches.length ? `${finder.index + 1} of ${finder.matches.length}` : "No match") : ""}</span>
      <button title="Previous match (Shift+Return)" onclick={() => stepMatch(-1)}>Previous</button>
      <button title="Next match (Return)" onclick={() => stepMatch(1)}>Next</button>
      <button title="Close (Escape edits the match)" onclick={() => closeFind(false)}>Done</button>
    </div>
  {/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    class="outline"
    class:hide
    bind:this={scroller}
    role="tree"
    aria-label="Outline"
    aria-multiselectable="true"
    tabindex="0"
    onkeydown={key}
    onmousemove={mouseMove}
    onscroll={() => (scrollTop = scroller.scrollTop)}
  >
    <div class="space" bind:this={space} style:height="{tops[rows.length] + 48}px">
      {#each slice as i (rows[i].key)}
        {@const n = rows[i]}
        {@const v = version}
        <div
          class="orow"
          class:title={i === 0}
          class:selected={picked.has(n)}
          class:found={found.has(n)}
          class:current={currentFound === n}
          class:done={v >= 0 && n.state === "done"}
          data-i={i}
          role="treeitem"
          aria-level={depths[i] + 1}
          aria-expanded={v >= 0 && n.children.length ? n.expanded : undefined}
          aria-selected={picked.has(n)}
          style:top="{tops[i]}px"
          style:padding-left="{18 + Math.max(0, depths[i] - 1) * INDENT}px"
          onmousedown={(e) => mouseDown(e, n)}
          oncontextmenu={(e) => {
            // In the row in the edit, the menu of the browser opens.
            if (editing?.node === n || e.shiftKey) return;
            pick([n]);
            // The Mac app adds its items to the menu of the web view.
            if (!oncontext) return;
            e.preventDefault();
            oncontext(e.clientX, e.clientY, { task: n !== model.note });
          }}
          ondblclick={(e) => doubleClick(e, n)}
        >
          {#if i > 0}
            {#if v >= 0 && n.children.length}
              <button class="fold" class:open={v >= 0 && n.expanded} tabindex="-1" aria-label={n.expanded ? "Collapse" : "Expand"} onmousedown={(e) => e.stopPropagation()} onclick={() => timed(n.expanded ? "collapse" : "expand", () => toggle(n))}>
                <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M3 2l4 3-4 3z" /></svg>
              </button>
            {:else}
              <span class="dot" aria-hidden="true"></span>
            {/if}
          {/if}
          {#if v >= 0 && n.state && n !== model.note}
            <button class="box" class:checked={n.state === "done"} tabindex="-1" aria-label={n.state === "done" ? "Reopen" : "Mark done"} onmousedown={(e) => e.stopPropagation()} onclick={() => timed("done", () => toggleDone([n]))}></button>
          {/if}
          {#if editing?.node === n}
            <div class="text editing" use:rowEditor={editing}></div>
          {:else}
            <div class="text">{@html rowHTML(v >= 0 ? n.text : "", hide, doneNotes)}</div>
          {/if}
          {#if i === 0 && n === model.note && hide && v >= 0}
            <!-- The tag line of the note as badges (F075). -->
            {@const tags = v >= 0 ? model.tags() : []}
            <div class="tagbar" class:empty={!tags.length} onmousedown={(e) => e.stopPropagation()} role="group" aria-label="Tags">
              {#each tags as tag (tag)}
                <span class="badge">#{tag}{#if !readOnly}<button class="remove" title="Remove the tag #{tag}" aria-label="Remove the tag #{tag}" onclick={() => changeTags(removeTag(model.noteText, tag))}>×</button>{/if}</span>
              {/each}
              {#if !readOnly}
                {#if addingTag}
                  <input class="taginput" placeholder="tag" aria-label="New tag" spellcheck="false" use:focusNow onkeydown={tagKey} onblur={() => (addingTag = false)} />
                {:else}
                  <button class="add" title="Add a tag to the note" onclick={() => (addingTag = true)}>+ Tag</button>
                {/if}
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </div>
  {#if pending || hidesDone}
    <div class="foot" role="status">
      {#if pending}<kbd>{pending}</kbd>{/if}
      {#if hidesDone}<span>Done items hidden</span>{/if}
    </div>
  {/if}
  </div>
</div>

<style>
  :global(#outline) > .outline-box { height: 100%; }

  .outline-box[hidden] { display: none; }

  .presentation-bar {
    display: flex;
    justify-content: flex-end;
    flex: none;
    padding: 4px 16px;
  }

  .presentation-bar label {
    color: var(--secondary-text);
    font-size: 12px;
  }

  .presentation-bar select {
    margin-inline-start: 4px;
    background: var(--background);
    color: var(--text);
    font: inherit;
    border: 1px solid var(--border, color-mix(in srgb, currentColor 24%, transparent));
    border-radius: 6px;
    padding: 4px;
  }

  .outline-box {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .path {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    max-width: var(--outline-width, calc(100% - 2 * clamp(24px, 6vw, 96px) + 48px));
    width: 100%;
    margin: 0 auto;
    padding: 4px 24px 0;
    color: var(--secondary-text);
    font-size: 13px;
  }

  .path button {
    border: 0;
    background: none;
    padding: 2px 4px;
    border-radius: 4px;
    color: inherit;
    cursor: pointer;
  }

  .path button:hover {
    background: var(--selected-row);
  }

  .foot {
    flex: none;
    display: flex;
    gap: 12px;
    padding: 4px 16px;
    color: var(--secondary-text);
    font: 11px var(--mono);
  }

  .foot kbd {
    color: var(--blood-red);
    font: inherit;
  }

  .outline {
    flex: 1;
    min-height: 0;
    overflow: auto;
    position: relative;
    outline: none;
    background: var(--background);
    font: var(--reading-size, 16px) / var(--reading-height, 1.4) var(--note-font, var(--sans));
  }

  .space {
    position: relative;
    max-width: var(--outline-width, calc(100% - 2 * clamp(24px, 6vw, 96px) + 48px));
    margin: 0 auto;
  }

  .orow {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 3px 24px 3px 18px;
    border-radius: 6px;
    cursor: default;
  }

  .orow.title {
    flex-wrap: wrap;
    padding-top: 24px;
    padding-bottom: 10px;
    font-size: 1.5em;
    font-weight: 700;
  }

  .tagbar {
    flex-basis: 100%;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.35em;
    padding-top: 0.4em;
    font-size: 0.55em;
    font-weight: 400;
  }

  .tagbar .badge {
    display: inline-flex;
    align-items: center;
    gap: 0.15em;
    color: var(--blood-red);
    background: var(--editor-pill);
    border-radius: 0.7em;
    padding: 0.1em 0.3em 0.1em 0.55em;
  }

  .tagbar button {
    font: inherit;
    color: var(--editor-secondary);
    background: none;
    border: 0;
    border-radius: 0.6em;
    padding: 0 0.3em;
    cursor: pointer;
  }

  .tagbar button:hover {
    color: var(--text);
  }

  .tagbar.empty .add {
    opacity: 0.45;
  }

  .tagbar.empty .add:hover,
  .tagbar.empty .add:focus-visible {
    opacity: 1;
  }

  .taginput {
    font: inherit;
    color: var(--text);
    background: var(--background);
    border: 1px solid var(--editor-syntax);
    border-radius: 0.6em;
    padding: 0.05em 0.5em;
    width: 9em;
    outline: none;
  }

  .orow.selected {
    background: var(--selected-row);
  }

  .outline:focus .orow.selected {
    box-shadow: inset 3px 0 0 var(--blood-red);
  }

  /* Find in the note (F085): each row with a match, and the row of the current match. */
  .orow.found {
    background: color-mix(in srgb, var(--blood-red) 10%, transparent);
  }

  .orow.found.current {
    background: color-mix(in srgb, var(--blood-red) 24%, transparent);
  }

  .findbar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: var(--outline-width, calc(100% - 2 * clamp(24px, 6vw, 96px) + 48px));
    width: 100%;
    margin: 0 auto;
    padding: 6px 24px;
    font-size: 13px;
  }

  .findbar input {
    flex: 1;
    min-width: 8em;
  }

  .findbar .count {
    color: var(--secondary-text);
    font: 11px var(--mono);
    min-width: 6em;
  }

  .orow.done .text {
    color: var(--editor-secondary);
    text-decoration: line-through;
  }

  .text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .fold,
  .dot,
  .box {
    flex: none;
    width: 16px;
    height: 16px;
    margin-top: 0.2em;
  }

  .fold {
    border: 0;
    padding: 2px;
    background: none;
    cursor: pointer;
  }

  .fold svg {
    width: 12px;
    height: 12px;
    fill: var(--editor-secondary);
    transition: transform 0.1s;
  }

  .fold.open svg {
    transform: rotate(90deg);
  }

  .dot::before {
    content: "";
    display: block;
    width: 5px;
    height: 5px;
    margin: 5.5px;
    border-radius: 50%;
    background: var(--editor-secondary);
  }

  .box {
    border: 1.5px solid var(--blood-red);
    border-radius: 3px;
    background: none;
    padding: 0;
    cursor: pointer;
    width: 14px;
    height: 14px;
    margin-top: 0.3em;
  }

  .box.checked {
    background: var(--blood-red);
  }

  .text :global(.cz-row-line.cz-line-heading1),
  .text :global(.cz-row-line.cz-line-heading2),
  .text :global(.cz-row-line.cz-line-heading3) {
    padding: 0.2em 0;
  }
</style>
