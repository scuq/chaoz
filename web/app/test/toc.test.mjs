// The table of contents of a text note (F073).
import { test } from "node:test";
import assert from "node:assert/strict";
import { isToc, headings, depths } from "../src/lib/toc.js";
import { title, preview } from "../src/lib/preview.js";

test("toc: the line, the headings, and their depths", () => {
  assert.ok(isToc("[[_TOC_]]"));
  assert.ok(isToc("  [[_toc_]]  "));
  assert.ok(!isToc("see [[_TOC_]]"));
  assert.ok(!isToc("    [[_TOC_]]"));
  const lines = ["Title", "[[_TOC_]]", "## One ##", "text #tag", "```", "# code", "```", "### Two **b**", "#", "#nospace"];
  const list = headings(lines, (n) => n === 6);
  assert.deepEqual(list, [
    { level: 2, text: "One", line: 3 },
    { level: 3, text: "Two **b**", line: 8 },
  ]);
  assert.deepEqual(depths(list), [0, 1]);
});

test("toc: the note list leaves the line out", () => {
  assert.equal(title("[[_TOC_]]\nReal title"), "Real title");
  assert.equal(preview("Title\n[[_TOC_]]\nbody"), "body");
});
