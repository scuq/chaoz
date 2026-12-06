// The commands of the editor make the text that the commands of the app make: the cases of
// StylerTests.swift of the app (F056).
import test from "node:test";
import assert from "node:assert/strict";
import { edit, newline } from "../src/lib/commands.js";

const apply = (t, e) => (e ? t.slice(0, e.from) + e.insert + t.slice(e.to) : t);
const run = (c, t, at, len = 0) => apply(t, edit(c, t, at, at + len));

test("commands as edits", () => {
  assert.equal(run("italic", "a b", 2, 1), "a *b*");
  assert.equal(run("italic", "a *b*", 3, 1), "a b");
  assert.equal(run("code", "x", 1), "x``");
  assert.equal(run("heading2", "# t", 0), "## t");
  assert.equal(run("heading0", "### t", 0), "t");
  // F025: a table under the line, or on an empty line.
  assert.equal(run("table", "text", 2), "text\n\n| Column | Column |\n|---|---|\n|  |  |\n");
  assert.equal(run("table", "a\n\nb", 2), "a\n| Column | Column |\n|---|---|\n|  |  |\nb");
  assert.equal(run("task", "  - item", 0), "  - [ ] item");
  assert.equal(run("task", "- [x] item", 0), "item");
  assert.equal(run("bulletList", "a\nb\n", 0, 3), "- a\n- b\n");
  assert.equal(run("toggleDone", "plain", 0), "plain");
  assert.equal(run("task", "* item", 0), "* [ ] item");
  assert.equal(run("task", "3. item", 0), "3. [ ] item");
  assert.equal(run("toggleDone", "+ [ ] t", 0), "+ [x] t");
  assert.equal(run("toggleDone", "* [X] t", 0), "* [ ] t");
  assert.equal(run("bulletList", "* [ ] t", 0), "t");
});

test("the selection after a command", () => {
  const b = edit("bold", "a word b", 2, 6);
  assert.deepEqual([b.anchor, b.head], [4, 8]);
  const l = edit("link", "see this", 4, 8);
  assert.equal(apply("see this", l), "see [this]()");
  assert.deepEqual([l.anchor, l.head], [11, 11]);
  const t = edit("table", "", 0, 0);
  assert.equal(apply("", t).slice(t.anchor, t.head), "Column");
  // One line keeps the cursor in its text.
  const h = edit("heading1", "title", 3, 3);
  assert.deepEqual([h.anchor, h.head], [5, 5]);
  assert.equal(edit("toggleDone", "plain", 0, 0), null);
  assert.equal(apply("a ~~b~~ c", edit("strikethrough", "a ~~b~~ c", 4, 5)), "a b c");
  assert.equal(apply("one\ntwo", edit("quote", "one\ntwo", 0, 7)), "> one\n> two");
});

test("Return continues lists and quotes", () => {
  const enter = (t) => {
    const e = newline(t, t.length, t.length);
    return e ? apply(t, e) : t + "\n";
  };
  assert.equal(enter("* item"), "* item\n* ");
  assert.equal(enter("- item"), "- item\n- ");
  assert.equal(enter("  + item"), "  + item\n  + ");
  assert.equal(enter("9. item"), "9. item\n10. ");
  assert.equal(enter("1) item"), "1) item\n2) ");
  assert.equal(enter("* [x] done"), "* [x] done\n* [ ] ");
  assert.equal(enter("> quote"), "> quote\n> ");
  assert.equal(enter("> * item"), "> * item\n> * ");
  assert.equal(enter("a\n* "), "a\n", "an empty item ends the list");
  assert.equal(enter("plain"), "plain\n");
  assert.equal(enter("*bold*"), "*bold*\n");
});
