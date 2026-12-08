// The outline of a note in the web client (F058, ADR-038, ADR-023): the page keeps a copy of the
// tree. A command changes the store first, with one call to the worker, then the copy. The
// commands of one outline run one at a time, in order (`run`). The model is OutlineModel.swift
// of the app.

import { tagLineOf, addTag, removeTag, applyChange } from "./tagline.js";

let keys = 0;

/// The tag that makes an outline a checklist (F074): #list, or a tag below it such as
/// #list/shop.
const listTag = /(^|\s)#list(?=$|[\s\/.,;:!?)])/i;
/// True if the text of a note has the tag of a checklist.
export const isList = (text) => listTag.test(text);

/// One item of the outline.
export class Node {
  constructor(id, text, state = "") {
    this.id = id;
    this.text = text;
    /// "", "open", or "done" (F016).
    this.state = state;
    this.parent = null;
    this.children = [];
    /// The children show.
    this.expanded = true;
    /// The measured height of the row, or null until the row was on the screen.
    this.height = null;
    /// A key for the list of rows: the id comes from the store after the node.
    this.key = ++keys;
  }
  get index() {
    return this.parent ? this.parent.children.indexOf(this) : 0;
  }
  get previous() {
    const i = this.index;
    return i > 0 ? this.parent.children[i - 1] : null;
  }
  get next() {
    if (!this.parent) return null;
    return this.parent.children[this.index + 1] ?? null;
  }
}

/// The outline of one note. `rows` is the answer of the worker call `outline`: [id, parent,
/// text, state], the note first. `edit(steps)` sends the steps of one command to the store
/// (`outline_edit` of the core) and gives the ids of the new items.
export class Outline {
  constructor(rows, edit) {
    const [id, , text, state] = rows[0];
    const nl = text.indexOf("\n");
    /// The text of the note after its first line, with the line break (ADR-023). The outline
    /// shows only the first line; an edit of it keeps this text.
    this.rest = nl < 0 ? "" : text.slice(nl);
    this.note = new Node(id, nl < 0 ? text : text.slice(0, nl), state);
    /// Holds the note as its only child: not an item of the store.
    this.container = new Node("", "");
    this.note.parent = this.container;
    this.container.children = [this.note];
    this.byId = new Map([[id, this.note]]);
    for (let i = 1; i < rows.length; i++) {
      const [cid, parent, ctext, cstate] = rows[i];
      const p = this.byId.get(parent);
      if (!p) continue;
      const n = new Node(cid, ctext, cstate);
      n.parent = p;
      p.children.push(n);
      this.byId.set(cid, n);
    }
    this.edit = edit;
    this.chain = Promise.resolve();
  }

  /// True if the answer of `outline` has the same items, texts, and states as this copy.
  same(rows) {
    if (rows[0][2] !== this.noteText || rows[0][3] !== this.note.state) return false;
    let k = 1;
    let fine = true;
    const walk = (n) => {
      for (const c of n.children) {
        const r = rows[k++];
        if (!r || r[0] !== c.id || r[1] !== n.id || r[2] !== c.text || r[3] !== c.state) return (fine = false);
        walk(c);
        if (!fine) return;
      }
    };
    walk(this.note);
    return fine && k === rows.length;
  }

  /// The whole text of the note.
  get noteText() {
    return this.note.text + this.rest;
  }

  /// Sends steps to the store after the steps before them. `build()` makes the steps when they
  /// go, so that the ids of new items are there. `then(ids)` gets the ids of the new items.
  /// Gives a promise of the end. An error goes to `onfail`.
  send(build, then = () => {}) {
    const r = this.chain.then(async () => {
      const steps = build();
      if (!steps.length) return;
      then(await this.edit(steps));
    });
    this.chain = r.catch((e) => this.onfail(e));
    return this.chain;
  }

  /// The store refused steps: the caller reads the outline again.
  onfail() {}

  /// The steps before now are in the store.
  idle() {
    return this.chain;
  }

  /// The expanded state of an old copy of this outline, for a reload.
  keepState(old) {
    for (const [id, n] of old.byId) {
      const mine = this.byId.get(id);
      if (!mine) continue;
      if (!n.expanded) mine.expanded = false;
      if (mine.text === n.text) mine.height = n.height;
    }
  }

  /// The depth of an item: 0 for the note, 1 for its children.
  depth(n) {
    let d = -1;
    for (let p = n.parent; p; p = p.parent) d++;
    return d;
  }

  /// True if the note is a checklist (F074): its text has the tag #list.
  get list() {
    return isList(this.noteText);
  }

  /// The rows that show: the note, then each item whose parents are expanded. With `hidesDone`,
  /// done items and their branches do not show. With `hoist`, the item and its branch only.
  /// With `doneLast`, the done items of each level show after the other items of the level
  /// (F074): the order in the store does not change.
  rows({ hidesDone = false, hoist = null, doneLast = false } = {}) {
    const out = [];
    const show = (c) => {
      out.push(c);
      if (c.expanded) walk(c);
    };
    const walk = (n) => {
      for (const c of n.children) if (c.state !== "done" || !(hidesDone || doneLast)) show(c);
      if (doneLast && !hidesDone) for (const c of n.children) if (c.state === "done") show(c);
    };
    const top = hoist ?? this.note;
    out.push(top);
    if (top.expanded) walk(top);
    return out;
  }

  // ---------- structure commands ----------
  // Each changes the copy at once and sends its steps to the store behind the steps before it.
  // If the store refuses a step, `onfail` runs, and the view reads the outline again.

  /// Items become the last child of the sibling above them, each in turn. Gives the moved items.
  indent(nodes) {
    const moves = [];
    for (const n of nodes) {
      const p = n.previous;
      if (n === this.note || !p) continue;
      n.parent.children.splice(n.index, 1);
      p.children.push(n);
      n.parent = p;
      p.expanded = true;
      moves.push([n, "last", p]);
    }
    this.sendMoves(moves);
    return moves.map((m) => m[0]);
  }

  /// Items move after their parent, the last first. An item whose parent is also in the list
  /// goes with its parent.
  outdent(nodes) {
    const moves = [];
    for (const n of [...nodes].reverse()) {
      const q = n.parent;
      if (n === this.note || !q || q === this.note || q === this.container || nodes.includes(q)) continue;
      const g = q.parent;
      q.children.splice(n.index, 1);
      g.children.splice(q.index + 1, 0, n);
      n.parent = g;
      moves.push([n, "after", q]);
    }
    this.sendMoves(moves);
    return moves.map((m) => m[0]);
  }

  /// Moves [node, position, at] to the store, with the ids that the items have when they go.
  sendMoves(moves) {
    if (moves.length) this.send(() => moves.map(([n, pos, at]) => ["move", n.id, pos, at.id]));
  }

  /// One step up or down at the same depth: past the sibling, or at the edge of the level into
  /// the end of the parent above or the start of the parent below. False at the top or the end.
  step(n, down) {
    if (n === this.note) return false;
    const p = n.parent;
    const other = down ? n.next : n.previous;
    if (other) {
      const i = n.index;
      p.children.splice(i, 1);
      p.children.splice(i + (down ? 1 : -1), 0, n);
      this.sendMoves([[n, down ? "after" : "before", other]]);
      return true;
    }
    if (p === this.note) return false;
    const target = down ? p.next : p.previous;
    if (!target) return false;
    p.children.splice(n.index, 1);
    if (down) target.children.unshift(n);
    else target.children.push(n);
    n.parent = target;
    target.expanded = true;
    this.sendMoves([[n, down ? "first" : "last", target]]);
    return true;
  }

  /// To the top or the end of its level. False if it is there already.
  moveToEdge(n, down) {
    if (n === this.note || !(down ? n.next : n.previous)) return false;
    const p = n.parent;
    p.children.splice(n.index, 1);
    if (down) p.children.push(n);
    else p.children.unshift(n);
    this.sendMoves([[n, down ? "last" : "first", p]]);
    return true;
  }

  /// A new empty item below or above `n`, or as its first child. Below or above the note is its
  /// first child. With no `n`, the last child of the note. The item has its id when the store
  /// made it. `state` makes it a task: the items of a checklist are open tasks (F074).
  add(place, n, state = "") {
    if (n === this.note) place = "child";
    let parent, index, pos;
    if (!n) [parent, index, pos, n] = [this.note, this.note.children.length, "last", this.note];
    else if (place === "below") [parent, index, pos] = [n.parent, n.index + 1, "after"];
    else if (place === "above") [parent, index, pos] = [n.parent, n.index, "before"];
    else [parent, index, pos] = [n, 0, "first"];
    const node = this.insert(new Node(null, "", state), parent, index);
    const at = n;
    this.send(() => [["create", pos, at.id, "", state]], ([id]) => this.named(node, id));
    return node;
  }

  insert(node, parent, index) {
    node.parent = parent;
    parent.children.splice(index, 0, node);
    parent.expanded = true;
    if (node.id) this.byId.set(node.id, node);
    return node;
  }

  /// A new item got its id from the store.
  named(node, id) {
    node.id = id;
    this.byId.set(id, node);
  }

  /// Splits the item at `at` (UTF-16): the text after it becomes a new item, the first child if
  /// the item shows children, else the next sibling. Gives the new item, with `state`.
  split(n, at, intoChildren = n.children.length > 0 && n.expanded, state = "") {
    intoChildren = intoChildren || n === this.note;
    const tail = n.text.slice(at);
    n.text = n.text.slice(0, at);
    n.height = null;
    const node = intoChildren ? this.insert(new Node(null, tail, state), n, 0) : this.insert(new Node(null, tail, state), n.parent, n.index + 1);
    this.send(
      () => [...(tail ? [["splice", n.id, at, tail.length, ""]] : []), ["create", intoChildren ? "first" : "after", n.id, tail, state]],
      ([id]) => this.named(node, id),
    );
    return node;
  }

  /// Merges `n` into `target`, the row above it: the text joins the text of the target, and the
  /// children move to the end of the children of the target. The item goes to the trash. Gives
  /// the length of the text of the target before the merge.
  merge(n, target) {
    const caret = target.text.length;
    const text = n.text;
    const kids = [...n.children];
    target.text += text;
    target.height = null;
    n.parent.children.splice(n.index, 1);
    for (const c of kids) c.parent = target;
    target.children.push(...kids);
    if (kids.length) target.expanded = true;
    n.children = [];
    this.byId.delete(n.id);
    this.send(() => [...(text ? [["splice", target.id, caret, 0, text]] : []), ...kids.map((c) => ["move", c.id, "last", target.id]), ["trash", n.id]]);
    return caret;
  }

  /// The items and their branches go to the trash. Never the note. Gives the items that went.
  remove(nodes) {
    nodes = nodes.filter((n) => n !== this.note && n.parent && !nodes.some((m) => m !== n && this.within(n, m)));
    for (const n of nodes) {
      n.parent.children.splice(n.index, 1);
      this.forget(n);
    }
    if (nodes.length) this.send(() => nodes.map((n) => ["trash", n.id]));
    return nodes;
  }

  /// True if `n` is below `m`.
  within(n, m) {
    for (let p = n.parent; p; p = p.parent) if (p === m) return true;
    return false;
  }

  forget(n) {
    if (n.id) this.byId.delete(n.id);
    n.children.forEach((c) => this.forget(c));
  }

  /// The task state of the items.
  setState(nodes, state) {
    nodes = nodes.filter((n) => n !== this.note);
    for (const n of nodes) n.state = state;
    if (nodes.length) this.send(() => nodes.map((n) => ["state", n.id, state]));
  }

  /// Each item of the note, in the order of the store.
  items() {
    const out = [];
    const walk = (n) => n.children.forEach((c) => (out.push(c), walk(c)));
    walk(this.note);
    return out;
  }

  /// The tags of the tag line of the note (F075).
  tags() {
    return tagLineOf(this.noteText)?.tags ?? [];
  }

  /// Changes of the whole text of the note, its title and the text after it, in order:
  /// [{ at, delete, insert }] in UTF-16 units.
  changeNote(changes) {
    let text = this.noteText;
    for (const c of changes) text = applyChange(text, c);
    const nl = text.indexOf("\n");
    this.note.text = nl < 0 ? text : text.slice(0, nl);
    this.rest = nl < 0 ? "" : text.slice(nl);
    this.note.height = null;
    return this.send(() => changes.map((c) => ["splice", this.note.id, c.at, c.delete, c.insert]));
  }

  /// Makes the note a checklist, or an outline again (F074): the tag #list goes to the tag line
  /// of the note (F075), or each #list tag leaves the tag line and the title. Gives the changes
  /// of the text in order, to undo them in the reverse order: [{ at, delete, insert, removed }].
  setList(on) {
    const changes = [];
    let text = this.noteText;
    const change = (c) => {
      if (!c) return;
      changes.push(c);
      text = applyChange(text, c);
    };
    if (on && !isList(text)) change(addTag(text, "list"));
    if (!on) {
      change(removeTag(text, "list"));
      // From the end of the title, so that each position is one of the text at that time.
      const title = text.split("\n", 1)[0];
      for (const m of [...title.matchAll(/\s*#list(?=$|[\s.,;:!?)])/gi)].reverse()) change({ at: m.index, delete: m[0].length, insert: "", removed: m[0] });
    }
    if (changes.length) this.changeNote(changes);
    return changes;
  }

  /// A change of the text of an item in its editor: [{ at, delete, insert }] in UTF-16 units.
  /// The copy has the text at once; the store gets it in the order of the commands.
  save(n, changes, text) {
    n.text = text;
    n.height = null;
    return this.send(() => changes.map((c) => ["splice", n.id, c.at, c.delete, c.insert]));
  }

  /// Duplicate (F015): a copy of each item with its branch, after the item. An item inside
  /// another item of the list goes with that one. Gives the copies.
  duplicate(nodes) {
    const tops = nodes.filter((n) => n !== this.note && n.parent && !nodes.some((m) => m !== n && this.within(n, m)));
    const made = [];
    const steps = [];
    const plan = []; // [node, step index]
    const copy = (n, parent, index, at) => {
      const ref = `$${steps.length}`;
      steps.push(at);
      const c = this.insert(new Node(null, n.text, n.state), parent, index);
      c.expanded = n.expanded;
      plan.push(c);
      n.children.forEach((k, i) => copy(k, c, i, () => ["create", "last", ref, k.text, k.state]));
      return c;
    };
    // In reverse, so that the index of each item stays right.
    for (const n of [...tops].reverse()) made.unshift(copy(n, n.parent, n.index + 1, () => ["create", "after", n.id, n.text, n.state]));
    this.send(
      () => steps.map((f) => f()),
      (ids) => plan.forEach((c, k) => this.named(c, ids[k])),
    );
    return made;
  }

  /// Paste (F017): the items of the text below the item, at its level, with their hierarchy;
  /// with no item or the note, at the end of the note. Gives the new items.
  paste(text, anchor) {
    let last = anchor === this.note ? null : anchor;
    const top = last?.parent ?? this.note;
    const stack = [];
    const made = [];
    const steps = [];
    for (const e of hierarchy(text)) {
      const depth = Math.min(e.depth, stack.length);
      stack.length = depth;
      const parent = stack.length ? stack[stack.length - 1] : null;
      const ref = `$${steps.length}`;
      let node;
      if (depth === 0 && last) {
        const after = last;
        steps.push(() => ["create", "after", after.ref ?? after.id, e.text, e.state]);
        node = this.insert(new Node(null, e.text, e.state), top, after.index + 1);
      } else if (depth === 0) {
        steps.push(() => ["create", "last", top.id, e.text, e.state]);
        node = this.insert(new Node(null, e.text, e.state), top, top.children.length);
      } else {
        const p = parent;
        steps.push(() => ["create", "last", p.ref, e.text, e.state]);
        node = this.insert(new Node(null, e.text, e.state), p, p.children.length);
      }
      node.ref = ref;
      if (depth === 0) last = node;
      stack.push(node);
      made.push(node);
    }
    this.send(
      () => steps.map((f) => f()),
      (ids) =>
        made.forEach((n, k) => {
          this.named(n, ids[k]);
          delete n.ref;
        }),
    );
    return made;
  }

  /// Lines to Items (ADR-023): each line of the note text after the first becomes an item. Two
  /// spaces or a tab are one level, and a list mark (-, *, +) goes. The note keeps its first
  /// line. Gives the new items; none if the note has one line.
  linesToItems() {
    const lines = this.noteText.split("\n");
    if (lines.length < 2) return [];
    const steps = [];
    const made = [];
    const stack = []; // { width, node, ref }
    let lastTop = null;
    let top = 0;
    for (const line of lines.slice(1)) {
      let width = 0;
      let i = 0;
      while (line[i] === " " || line[i] === "\t") width += line[i++] === "\t" ? 2 : 1;
      let rest = line.slice(i);
      for (const m of ["- ", "* ", "+ "]) {
        if (rest.startsWith(m)) {
          rest = rest.slice(2);
          break;
        }
      }
      const text = rest.trim();
      if (!text) continue;
      while (stack.length && stack[stack.length - 1].width >= width) stack.pop();
      const parent = stack.length ? stack[stack.length - 1] : null;
      const ref = `$${made.length}`;
      if (!parent) steps.push(["create", lastTop ? "after" : "first", lastTop ? lastTop.ref : this.note.id, text]);
      else steps.push(["create", "last", parent.ref, text]);
      const p = parent?.node ?? this.note;
      // The items go before the old children of the note.
      const node = this.insert(new Node(null, text), p, p === this.note ? top++ : p.children.length);
      const entry = { width, node, ref };
      if (!parent) lastTop = entry;
      stack.push(entry);
      made.push(node);
    }
    steps.push(["text", this.note.id, lines[0]]);
    this.note.text = lines[0];
    this.rest = "";
    this.send(
      () => steps,
      (ids) => made.forEach((n, k) => this.named(n, ids[k])),
    );
    return made;
  }

  /// Items to Text (ADR-023): the items become Markdown list lines after the note text and go to
  /// the trash. Gives the new text of the note.
  itemsToText() {
    if (!this.note.children.length) return this.noteText;
    const list = markdownList(this.note.children);
    const body = this.noteText.replace(/^\n+|\n+$/g, "");
    const text = body ? `${body}\n\n${list}` : list;
    const kids = this.note.children;
    for (const c of kids) this.forget(c);
    this.note.children = [];
    this.note.text = text;
    this.rest = "";
    this.send(() => [["text", this.note.id, text], ...kids.map((c) => ["trash", c.id])]);
    return text;
  }
}

/// The lines of pasted text as items (F017): the indentation gives the level (a tab counts as
/// four spaces), list marks go, and [ ] and [x] give open and done tasks. Empty lines go.
export function hierarchy(text) {
  const out = [];
  const widths = [];
  for (const line of text.split(/\r\n|\r|\n/)) {
    let width = 0;
    let i = 0;
    while (line[i] === " " || line[i] === "\t") width += line[i++] === "\t" ? 4 : 1;
    let t = line.slice(i).trim();
    if (!t) continue;
    t = t.replace(/^([-*+]|\d{1,9}[.)])\s+/, "");
    let state = "";
    const box = /^\[([ xX])\]\s*/.exec(t);
    if (box) {
      state = box[1] === " " ? "open" : "done";
      t = t.slice(box[0].length);
    }
    while (widths.length && widths[widths.length - 1] >= width) widths.pop();
    out.push({ depth: widths.length, text: t, state });
    widths.push(width);
  }
  return out;
}

/// Markdown with two spaces of indentation for each level, for the copy of a selection of items.
export function selectionMarkdown(nodes, depthOf) {
  const top = Math.min(...nodes.map(depthOf));
  return nodes.map((n) => "  ".repeat(depthOf(n) - top) + "- " + n.text).join("\n");
}

/// The items with their branches as Markdown list lines: a task is a task list item, and more
/// lines of an item are indented. The same text as OutlineExport.list of the app.
export function markdownList(items) {
  let out = "";
  const item = (n, depth) => {
    const indent = "  ".repeat(depth);
    const mark = n.state === "done" ? "- [x] " : n.state === "open" ? "- [ ] " : "- ";
    const lines = n.text.split("\n");
    out += indent + mark + lines[0] + "\n";
    for (const l of lines.slice(1)) out += l ? `${indent}  ${l}\n` : "\n";
    for (const c of n.children) item(c, depth + 1);
  };
  for (const c of items) item(c, 0);
  return out;
}
