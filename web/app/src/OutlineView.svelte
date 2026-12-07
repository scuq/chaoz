<script>
  // The outline of a note (F058, ADR-020, ADR-038): the note is the first row, its items follow.
  // Only the rows near the screen are in the page, and only the row in the edit has an editor.
  //
  // Command mode, where the outline opens: an item is selected and there is no text cursor. A
  // click selects. Return, Alt+Return and Shift+Return add an item below, above and as a child,
  // and edit it; on the title row Return adds its first child. F2 and a double-click edit. Up and
  // Down select, Left and Right collapse and expand, Tab and Shift+Tab indent and outdent,
  // Cmd+Shift+Up and Down (Ctrl+Shift else) move, Space marks a task done or open, Delete moves
  // the item to the trash.
  //
  // Edit mode: Return ends the edit; in an item that Return added, Return adds the next item, and
  // Return or Escape in such an item that is still empty removes it. Escape ends the edit.
  // Shift+Return is a new line, Alt+Return splits. Up and Down at the edge of the text go to the
  // next row, Backspace at the start merges the item into the row above, Tab and Shift+Tab indent
  // and outdent. In the title row, Tab is a tab.
  import { onMount, tick } from "svelte";
  import { createEditor, runCommand } from "./lib/editor.js";
  import { rowHTML } from "./lib/rowtext.js";

  /// `model` is an Outline (lib/outline.js). `onchange()` runs after each change of the outline,
  /// `onfail(error)` when the store refused a command: the caller reads the outline again.
  let { model, hide = false, readOnly = false, focus: takeFocus = true, onchange = () => {}, onfail = () => {} } = $props();

  const INDENT = 22;
  const MARGIN = 400; // pixels of rows above and below the screen
  const LINE = 22.4; // the line height of the text, 16px * 1.4
  const PAD = 6; // the space of a row above and below its text
  const CHAR = 7.6; // the mean width of a character of the text font

  let scroller = $state(null);
  let scrollTop = $state(0);
  let viewHeight = $state(800);
  let width = $state(700);
  /// The rows that show, their depths, and the top of each row (one more: the end).
  let rows = $state.raw([]);
  let depths = $state.raw([]);
  let tops = $state.raw(new Float64Array(1));
  /// A new value after each change of the copy that the rows draw.
  let version = $state(0);
  let selection = $state.raw([]);
  /// The row in the edit: { node, at, edge, x, point }, or null.
  let editing = $state.raw(null);
  /// The item that Return added and that is in the edit: Return adds the next one.
  let adding = null;
  let editor = null;
  /// The times of the commands for the benchmarks: { name, work, frame } in ms from the key.
  const times = [];
  /// The model that the rows show.
  let shown = model;

  // A new model from the caller: the note opened again. The rows show it, with the expanded
  // state of the same note.
  $effect(() => {
    const m = model;
    if (m === shown) return;
    if (m.note.id === shown.note.id) m.keepState(shown);
    shown = m;
    m.onfail = onfail;
    editing = null;
    adding = null;
    rebuild();
    if (takeFocus) focus();
  });

  const rowOf = (n) => rows.indexOf(n);
  const current = () => editing?.node ?? selection[selection.length - 1] ?? null;

  /// The height of a row before it was on the screen, from the length of its text.
  function estimate(n, depth) {
    const room = Math.max(120, width - 70 - depth * INDENT);
    if (n.estimate && n.estimate.text === n.text && n.estimate.room === room) return n.estimate.height;
    let lines = 0;
    for (const l of n.text.split("\n")) lines += Math.max(1, Math.ceil((l.length * CHAR) / room));
    const height = lines * LINE + PAD * 2;
    n.estimate = { text: n.text, room, height };
    return height;
  }

  /// The rows again from the tree: after each structure command.
  function rebuild() {
    const next = model.rows();
    const d = new Map([[model.note.parent, -1]]);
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

  // ---------- modes ----------

  /// The command mode, with the item selected.
  function navigate(n) {
    adding = null;
    editing = null;
    const i = rowOf(n);
    selection = i >= 0 ? [n] : [];
    scroller?.focus({ preventScroll: true });
    reveal(i);
  }

  /// The cursor goes into the row of the item, which shows: at an offset, at an edge of the text
  /// at x, or at a point of the screen.
  function edit(n, where = {}) {
    if (readOnly) return navigate(n);
    let opened = false;
    for (let p = n.parent; p && p !== model.container; p = p.parent) if (!p.expanded) (p.expanded = true), (opened = true);
    if (opened) rebuild();
    selection = [];
    reveal(rowOf(n));
    editing = { node: n, ...where };
  }

  /// The action of the text of the row in the edit: its editor, from its start to its end.
  function rowEditor(host, e) {
    const n = e.node;
    const at = e.at ?? n.text.length;
    const mine = createEditor({
      parent: host,
      text: n.text,
      at: Math.min(at, n.text.length),
      hide,
      label: n === model.note ? "Title of the outline" : "Item",
      keys: editKeys(n),
      onchange: (changes) => {
        model.save(n, changes, mine.text());
        onchange();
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
    mine.focus();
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
        if (editor === mine) editor = null;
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
      selection = nodes.filter((n) => rowOf(n) >= 0);
      reveal(rowOf(nodes[0]));
      scroller?.focus({ preventScroll: true });
    }
  }

  /// A new empty item, with the cursor in it.
  function add(place, n) {
    if (readOnly) return null;
    const created = model.add(place, n);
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
    const created = model.split(n, caret);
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
    model.indent(nodes);
    changed();
    refocus(nodes, caret);
  }

  function outdent(nodes, caret = null) {
    if (readOnly) return;
    model.outdent(nodes);
    changed();
    refocus(nodes, caret);
  }

  function step(n, down, caret = null) {
    if (readOnly || !model.step(n, down)) return;
    changed();
    refocus([n], caret);
  }

  function trash(nodes) {
    if (readOnly) return;
    const r = rowOf(nodes[0]);
    if (!model.remove(nodes).length) return;
    editing = null;
    changed();
    navigate(rows[Math.min(r, rows.length - 1)] ?? model.note);
  }

  /// Space, or a click on the box: a done item opens again, any other item is done.
  function toggleDone(nodes) {
    if (readOnly) return;
    nodes = nodes.filter((n) => n !== model.note);
    if (!nodes.length) return;
    model.setState(nodes, nodes.some((n) => n.state !== "done") ? "done" : "open");
    changed();
  }

  function toggle(n) {
    if (!n.children.length) return;
    n.expanded = !n.expanded;
    rebuild();
    // A selected item in the branch that closed gives its place to the item of the branch.
    if (selection.some((s) => rowOf(s) < 0)) selection = [n];
  }

  /// The keys of the command mode.
  function key(e) {
    if (e.target !== scroller) return;
    const mod = /Mac|iPhone|iPad/.test(navigator.platform) ? e.metaKey : e.ctrlKey;
    const n = current() ?? model.note;
    const run = (name, f) => {
      e.preventDefault();
      timed(name, f);
    };
    switch (e.key) {
      case "ArrowDown":
      case "ArrowUp": {
        if (mod && e.shiftKey) return run(e.key === "ArrowDown" ? "move down" : "move up", () => step(n, e.key === "ArrowDown"));
        if (mod || e.altKey) return;
        e.preventDefault();
        const r = Math.max(0, Math.min(rows.length - 1, rowOf(n) + (e.key === "ArrowDown" ? 1 : -1)));
        selection = [rows[r]];
        reveal(r);
        return;
      }
      case "ArrowLeft":
        if (mod || e.altKey || e.shiftKey) return;
        e.preventDefault();
        if (n.children.length && n.expanded) toggle(n);
        else if (n.parent && n.parent !== model.container && rowOf(n.parent) >= 0) navigate(n.parent);
        return;
      case "ArrowRight":
        if (mod || e.altKey || e.shiftKey) return;
        e.preventDefault();
        if (n.children.length && !n.expanded) toggle(n);
        return;
      case "Enter":
        if (mod || e.ctrlKey || e.metaKey) return;
        return run("add", () => startAdding(e.shiftKey ? "child" : e.altKey ? "above" : "below", n));
      case "Tab":
        if (mod || e.altKey) return;
        return run(e.shiftKey ? "outdent" : "indent", () => (e.shiftKey ? outdent(selection.length ? selection : [n]) : indent(selection.length ? selection : [n])));
      case "F2":
        e.preventDefault();
        return edit(n);
      case " ":
        if (mod || e.altKey || e.shiftKey) return;
        return run("done", () => toggleDone(selection.length ? selection : [n]));
      case "Delete":
      case "Backspace":
        if (mod || e.altKey || e.shiftKey) return;
        return run("delete", () => trash(selection.length ? selection : [n]));
    }
  }

  function click(e, n) {
    if (editing?.node === n) return;
    e.preventDefault();
    navigate(n);
  }

  function doubleClick(e, n) {
    if (editing?.node === n) return;
    e.preventDefault();
    adding = null;
    edit(n, { point: { x: e.clientX, y: e.clientY } });
  }

  // ---------- for the caller ----------

  /// The command mode with the first item selected, or the title row if there are no items.
  export function focus() {
    rebuild();
    navigate(model.note.children[0] ?? model.note);
  }

  /// A new copy of the outline from the store, for a change of a different tab or device. The
  /// expanded state, the selection, and the edit stay.
  export function reload(next) {
    const sel = selection.map((n) => n.id);
    const edited = editing ? { id: editing.node.id, at: caretOf() } : null;
    next.keepState(model);
    model = next;
    shown = next;
    model.onfail = onfail;
    editing = null;
    rebuild();
    selection = sel.map((id) => model.byId.get(id)).filter((n) => n && rowOf(n) >= 0);
    if (edited && model.byId.get(edited.id)) edit(model.byId.get(edited.id), { at: edited.at });
  }

  /// Runs a command of the editor in the row in the edit, such as bold.
  export const command = (name) => editor && runCommand(editor.view, name);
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
    if (takeFocus === "edit" && model.note.children[0]) edit(model.note.children[0], { at: 0 });
    else if (takeFocus) focus();
    else selection = [model.note.children[0] ?? model.note];
    return () => ro.disconnect();
  });
</script>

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
  onscroll={() => (scrollTop = scroller.scrollTop)}
>
  <div class="space" style:height="{tops[rows.length] + 48}px">
    {#each slice as i (rows[i].key)}
      {@const n = rows[i]}
      {@const v = version}
      <div
        class="orow"
        class:title={n === model.note}
        class:selected={selection.includes(n)}
        class:done={v >= 0 && n.state === "done"}
        data-i={i}
        role="treeitem"
        aria-level={depths[i] + 1}
        aria-expanded={v >= 0 && n.children.length ? n.expanded : undefined}
        aria-selected={selection.includes(n)}
        style:top="{tops[i]}px"
        style:padding-left="{18 + Math.max(0, depths[i] - 1) * INDENT}px"
        onmousedown={(e) => click(e, n)}
        ondblclick={(e) => doubleClick(e, n)}
      >
        {#if n !== model.note}
          {#if v >= 0 && n.children.length}
            <button class="fold" class:open={v >= 0 && n.expanded} tabindex="-1" aria-label={n.expanded ? "Collapse" : "Expand"} onmousedown={(e) => e.stopPropagation()} onclick={() => timed(n.expanded ? "collapse" : "expand", () => toggle(n))}>
              <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M3 2l4 3-4 3z" /></svg>
            </button>
          {:else}
            <span class="dot" aria-hidden="true"></span>
          {/if}
          {#if v >= 0 && n.state}
            <button class="box" class:checked={n.state === "done"} tabindex="-1" aria-label={n.state === "done" ? "Reopen" : "Mark done"} onmousedown={(e) => e.stopPropagation()} onclick={() => timed("done", () => toggleDone([n]))}></button>
          {/if}
        {/if}
        {#if editing?.node === n}
          <div class="text editing" use:rowEditor={editing}></div>
        {:else}
          <div class="text">{@html rowHTML(v >= 0 ? n.text : "", hide)}</div>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .outline {
    flex: 1;
    min-height: 0;
    overflow: auto;
    position: relative;
    outline: none;
    background: var(--background);
    font: 16px/1.4 var(--sans);
  }

  .space {
    position: relative;
    max-width: 44em;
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
    padding-top: 24px;
    padding-bottom: 10px;
    font-size: 1.5em;
    font-weight: 700;
  }

  .orow.selected {
    background: var(--selected-row);
  }

  .outline:focus .orow.selected {
    box-shadow: inset 3px 0 0 var(--blood-red);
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
