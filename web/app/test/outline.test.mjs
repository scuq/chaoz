// The model of the outline (F058): the copy changes at once, and the store gets the same tree.
// A fake store runs the steps of outline_edit.
import { test } from "node:test";
import assert from "node:assert/strict";
import { Outline, isList, markdownList, selectionMarkdown } from "../src/lib/outline.js";

/// A store with the steps of outline_edit, and the rows of `outline`.
function fakeStore(text) {
  let n = 0;
  const items = new Map([["note", { parent: "", text, state: "", kids: [] }]]);
  const place = (id, pos, at) => {
    const target = pos === "first" || pos === "last" ? at : items.get(at).parent;
    const kids = items.get(target).kids;
    const i = pos === "first" ? 0 : pos === "last" ? kids.length : kids.indexOf(at) + (pos === "after" ? 1 : 0);
    kids.splice(i, 0, id);
    items.get(id).parent = target;
  };
  const unlink = (id) => {
    const p = items.get(items.get(id).parent);
    p.kids.splice(p.kids.indexOf(id), 1);
  };
  return {
    items,
    async edit(steps) {
      const made = [];
      const ref = (x) => (x.startsWith("$") ? made[Number(x.slice(1))] : x);
      for (const s of steps) {
        if (s[0] === "create") {
          const id = `i${++n}`;
          items.set(id, { parent: "", text: s[3], state: s[4] ?? "", kids: [] });
          place(id, s[1], ref(s[2]));
          made.push(id);
        } else if (s[0] === "move") {
          unlink(ref(s[1]));
          place(ref(s[1]), s[2], ref(s[3]));
        } else if (s[0] === "trash") unlink(ref(s[1]));
        else if (s[0] === "state") items.get(ref(s[1])).state = s[2];
        else if (s[0] === "splice") {
          const it = items.get(ref(s[1]));
          it.text = it.text.slice(0, s[2]) + s[4] + it.text.slice(s[2] + s[3]);
        } else if (s[0] === "text") items.get(ref(s[1])).text = s[2];
      }
      return made;
    },
    rows() {
      const out = [["note", "", items.get("note").text, ""]];
      const walk = (id) => items.get(id).kids.forEach((k) => (out.push([k, id, items.get(k).text, items.get(k).state]), walk(k)));
      walk("note");
      return out;
    },
  };
}

const lines = (m) => {
  const out = [];
  const walk = (n, d) => n.children.forEach((c) => (out.push("  ".repeat(d) + c.text), walk(c, d + 1)));
  walk(m.note, 0);
  return out;
};

test("lines to items keep the hierarchy of the indentation, and the store has the same tree", async () => {
  const store = fakeStore("Packing\n- shirts\n  - blue\n\t- red\n- socks");
  const m = new Outline(store.rows(), store.edit);
  const made = m.linesToItems();
  assert.equal(made.length, 4);
  assert.deepEqual(lines(m), ["shirts", "  blue", "  red", "socks"]);
  await m.idle();
  assert.equal(m.noteText, "Packing");
  assert.ok(m.same(store.rows()));
  assert.ok(made.every((n) => m.byId.get(n.id) === n));
});

test("the commands change the copy at once, and the store after it in the same order", async () => {
  const store = fakeStore("List");
  const m = new Outline(store.rows(), store.edit);
  const a = m.add("child", m.note);
  m.save(a, [{ at: 0, delete: 0, insert: "a" }], "a");
  const b = m.add("below", a);
  m.save(b, [{ at: 0, delete: 0, insert: "bc" }], "bc");
  const c = m.split(b, 1);
  assert.deepEqual(lines(m), ["a", "b", "c"]);
  m.indent([b, c]);
  assert.deepEqual(lines(m), ["a", "  b", "  c"]);
  m.step(c, false);
  m.outdent([b]);
  assert.deepEqual(lines(m), ["a", "  c", "b"]);
  assert.equal(m.merge(b, c), 1);
  m.setState([c], "done");
  m.moveToEdge(a, true);
  await m.idle();
  assert.deepEqual(lines(m), ["a", "  cb"]);
  assert.ok(m.same(store.rows()), JSON.stringify(store.rows()));
  m.remove([a]);
  await m.idle();
  assert.deepEqual(store.rows(), [["note", "", "List", ""]]);
});

test("items to text make a Markdown list with tasks, as OutlineExport.list of the app", async () => {
  const store = fakeStore("Plan\nmore text");
  const m = new Outline(store.rows(), store.edit);
  const x = m.add("child", m.note);
  m.save(x, [{ at: 0, delete: 0, insert: "one\ntwo" }], "one\ntwo");
  const y = m.add("child", x);
  m.save(y, [{ at: 0, delete: 0, insert: "done" }], "done");
  m.setState([y], "done");
  const z = m.add("below", x);
  m.setState([z], "open");
  assert.equal(markdownList(m.note.children), "- one\n  two\n  - [x] done\n- [ ] \n");
  const text = m.itemsToText();
  await m.idle();
  assert.equal(text, "Plan\nmore text\n\n- one\n  two\n  - [x] done\n- [ ] \n");
  assert.deepEqual(store.rows(), [["note", "", text, ""]]);
});

test("a step that the store refuses calls onfail, and the steps after it still go", async () => {
  const store = fakeStore("Note");
  let calls = 0;
  const m = new Outline(store.rows(), (steps) => (++calls === 1 ? Promise.reject(new Error("read-only")) : store.edit(steps)));
  const failed = [];
  m.onfail = (e) => failed.push(e.message);
  m.add("child", m.note);
  m.add("child", m.note);
  await m.idle();
  assert.deepEqual(failed, ["read-only"]);
  assert.equal(store.rows().length, 2);
});

test("paste below an item makes items with the hierarchy and the tasks of the text, as in the app", async () => {
  const store = fakeStore("Note");
  const m = new Outline(store.rows(), store.edit);
  const a = m.add("child", m.note);
  m.save(a, [{ at: 0, delete: 0, insert: "a" }], "a");
  const b = m.add("below", a);
  m.save(b, [{ at: 0, delete: 0, insert: "b" }], "b");
  const b1 = m.add("child", b);
  m.save(b1, [{ at: 0, delete: 0, insert: "b1" }], "b1");
  const c = m.add("below", b);
  m.save(c, [{ at: 0, delete: 0, insert: "c" }], "c");
  const made = m.paste("- x\n\t- [ ] x1\n\t\t* x2\n  - [x] y1\n- z", b);
  assert.deepEqual(made.map((n) => n.text), ["x", "x1", "x2", "y1", "z"]);
  await m.idle();
  const tree = (n) => n.children.map((k) => k.text + (k.children.length ? `(${tree(k)})` : "")).join(" ");
  assert.equal(tree(m.note), "a b(b1) x(x1(x2) y1) z c");
  assert.deepEqual(made.map((n) => n.state), ["", "open", "", "done", ""]);
  assert.ok(m.same(store.rows()), JSON.stringify(store.rows()));
});

test("the copy of a selection is a Markdown list with the levels of the items", () => {
  const store = fakeStore("Note\n- a\n  - b\n- c");
  const m = new Outline(store.rows(), store.edit);
  const [a, b, c] = m.linesToItems();
  assert.deepEqual([m.depth(m.note), m.depth(a), m.depth(b)], [0, 1, 2]);
  assert.equal(selectionMarkdown([a, b, c], (n) => m.depth(n)), "- a\n  - b\n- c");
  assert.equal(selectionMarkdown([b], (n) => m.depth(n)), "- b");
});

test("a checklist: the tag #list, the done items last, new items as tasks, and the tag on and off (F074)", async () => {
  assert.ok(isList("Shop #list"));
  assert.ok(isList("#List/shop today"));
  assert.ok(!isList("Shop #lists"));
  assert.ok(!isList("a#list"));
  const store = fakeStore("Shop");
  const m = new Outline(store.rows(), store.edit);
  const [a, b, c] = ["a", "b", "c"].map((t) => {
    const n = m.add("child", m.note);
    m.save(n, [{ at: 0, delete: 0, insert: t }], t);
    return n;
  });
  // c, b, a in the store: each was the first child.
  const k = m.add("child", b, "open");
  m.save(k, [{ at: 0, delete: 0, insert: "k" }], "k");
  m.setState([c, k], "done");
  assert.ok(!m.list);
  const shown = (o) => m.rows(o).map((n) => n.text);
  assert.deepEqual(shown(), ["Shop", "c", "b", "k", "a"]);
  assert.deepEqual(shown({ doneLast: true }), ["Shop", "b", "k", "a", "c"]);
  assert.deepEqual(shown({ doneLast: true, hidesDone: true }), ["Shop", "b", "a"]);
  const on = m.setList(true);
  assert.deepEqual(on, [{ at: 4, delete: 0, insert: "\n#list", removed: "" }]);
  assert.equal(m.note.text, "Shop");
  assert.deepEqual(m.tags(), ["list"]);
  assert.ok(m.list);
  assert.deepEqual(m.setList(true), []);
  const s = m.split(a, 1, undefined, "open");
  assert.equal(s.state, "open");
  await m.idle();
  assert.ok(m.same(store.rows()), JSON.stringify(store.rows()));
  assert.equal(store.rows()[0][2], "Shop\n#list");
  assert.deepEqual(m.items().map((n) => n.text), ["c", "b", "k", "a", ""]);
  m.save(m.note, [{ at: 0, delete: 0, insert: "#list " }], "#list Shop");
  assert.deepEqual(m.setList(false).map((x) => x.removed), ["\n#list", "#list"]);
  assert.equal(m.note.text, " Shop");
  await m.idle();
  assert.equal(store.rows()[0][2], " Shop");
});
