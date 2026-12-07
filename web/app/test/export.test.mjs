// The export of a note with its outline (F060), with the cases of the app (OutlineCommandTests).
import { test } from "node:test";
import assert from "node:assert/strict";
import { Node, hierarchy } from "../src/lib/outline.js";
import { markdown, opml, strip, fileName } from "../src/lib/export.js";

function items() {
  const g = new Node("g", "Pack");
  const k = new Node("k", "bag\nbig", "done");
  const r = new Node("r", "Rest");
  k.parent = g;
  g.children = [k];
  return [r, g];
}

test("Markdown: the text without old markers, then the items", () => {
  assert.equal(markdown("Trip & more\n<!-- outline:g -->\nAfter", items()), "Trip & more\nAfter\n\n- Rest\n- Pack\n  - [x] bag\n    big\n");
  assert.equal(markdown("Just text", []), "Just text");
  assert.equal(strip("a\n  <!-- outline:x_1 -->  \nb\n<!-- outline:bad id -->"), "a\nb\n<!-- outline:bad id -->");
});

test("OPML: the note is the top outline, the items below it in their order", () => {
  const out = opml("Trip & more\n<!-- outline:g -->\nAfter", items());
  assert.ok(out.includes("<title>Trip &amp; more</title>"));
  assert.ok(out.includes('<outline text="Trip &amp; more" _note="After">'));
  assert.ok(out.includes('<outline text="bag" _note="big" _status="checked"/>'));
  assert.ok(out.indexOf("Rest") < out.indexOf("Pack"));
  assert.ok(out.startsWith('<?xml version="1.0" encoding="UTF-8"?>\n<opml version="2.0">'));
  assert.ok(opml("Empty", []).includes('<outline text="Empty"/>'));
});

test("the lines of pasted text give the levels, the tasks, and no list marks", () => {
  assert.deepEqual(hierarchy("- x\n\t- [ ] x1\n\t\t* x2\n  - [x] y1\n\n- z\n3. three"), [
    { depth: 0, text: "x", state: "" },
    { depth: 1, text: "x1", state: "open" },
    { depth: 2, text: "x2", state: "" },
    { depth: 1, text: "y1", state: "done" },
    { depth: 0, text: "z", state: "" },
    { depth: 0, text: "three", state: "" },
  ]);
});

test("the file name is the title of the note", () => {
  assert.equal(fileName("# Plan/B\n\ntext", "md"), "Plan-B.md");
});
