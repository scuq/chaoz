// Done notes (F091): the edit of Done with Note, the hidden lines of a text note and of a row.
import { test } from "node:test";
import assert from "node:assert/strict";
import { stamp, doneBlocks, doneNoteEdit, splitItem, itemDoneNote, isTaskOrDoneLine } from "../src/lib/donenote.js";
import { edit } from "../src/lib/commands.js";
import { rowHTML } from "../src/lib/rowtext.js";

const apply = (text, e) => ({ text: text.slice(0, e.from) + e.insert + text.slice(e.to), at: e.head });

test("done notes: the stamp is the local date and time", () => {
  assert.equal(stamp(new Date(2026, 11, 2, 9, 5)), "2026-12-02 09:05");
});

test("done notes: Done with Note on an open task, a plain line, and a task with a note", () => {
  const W = "2026-12-12 14:03";
  let r = apply("Plan\n- [ ] NetScaler 1\nend", doneNoteEdit("Plan\n- [ ] NetScaler 1\nend", 8, W));
  assert.equal(r.text, `Plan\n- [x] NetScaler 1\n  done: ${W} — \nend`);
  assert.equal(r.at, r.text.indexOf("\nend"));

  r = apply("  check NS2", doneNoteEdit("  check NS2", 3, W));
  assert.equal(r.text, `  - [x] check NS2\n    done: ${W} — `);

  const t = `- [x] NS1\n  done: ${W} — clean\nnext`;
  const e = doneNoteEdit(t, 3, W);
  r = apply(t, e);
  assert.equal(r.text, t, "a note that is there stays: no second one");
  assert.equal(r.at, t.indexOf("\nnext"));
  // From the line of the note, too.
  assert.equal(doneNoteEdit(t, t.indexOf("clean"), W).head, t.indexOf("\nnext"));
  // Through the commands of the editor.
  assert.equal(edit("doneNote", "- [ ] a", 0, 0).insert.startsWith("- [x] a\n  done: "), true);
});

test("done notes: the blocks of a text note cover the done lines under a task", () => {
  const t = "- [x] a\n  done: x\n  done: y\n- [ ] b\ndone: not under a task\n- [x] c\ndone: not indented";
  const b = doneBlocks(t);
  assert.equal(b.length, 1);
  assert.deepEqual(b[0].notes, ["x", "y"]);
  assert.equal(t.slice(b[0].taskEnd, b[0].end), "\n  done: x\n  done: y");
  assert.equal(isTaskOrDoneLine("- [x] a"), true);
  assert.equal(isTaskOrDoneLine("plain"), false);
});

test("done notes: an item hides its done notes behind a mark, unless they show", () => {
  const text = "Check NS1\ndone: 2026-12-12 14:03 — no IoC";
  assert.deepEqual(splitItem(text), { text: "Check NS1", notes: ["2026-12-12 14:03 — no IoC"] });
  const hidden = rowHTML(text, true, false);
  assert.match(hidden, /cz-done-mark" title="2026-12-12 14:03 — no IoC"/);
  assert.doesNotMatch(hidden, /cz-row-doneNote/);
  assert.match(rowHTML(text, true, true), /cz-row-doneNote/);
  assert.deepEqual(itemDoneNote("Check", "W"), { add: "\ndone: W — ", at: "Check\ndone: W — ".length });
  assert.deepEqual(itemDoneNote(text, "W"), { add: "", at: text.length });
});
