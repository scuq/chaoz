// The styler of the web client gives the runs that the styler of the app gives: the cases of
// StylerTests.swift (F006), and more.
import test from "node:test";
import assert from "node:assert/strict";
import { runs, fences, inFence } from "../src/lib/styler.js";

const names = (line, name, fence = false) => runs(line, fence).filter((r) => r[2] === name).map((r) => line.slice(r[0], r[1]));

test("inline styles", () => {
  const l = "a **b *c* d** `e*f*` ~~g~~ [h **i**](u) [[j]] #tag snake_case_word \\*no\\*";
  assert.deepEqual(names(l, "strong"), ["**b *c* d**", "**i**"]);
  assert.deepEqual(names(l, "emphasis"), ["*c*"]);
  assert.deepEqual(names(l, "code"), ["`e*f*`"]);
  assert.deepEqual(names(l, "strikethrough"), ["~~g~~"]);
  assert.deepEqual(names(l, "link"), ["[h **i**](u)", "[[j]]"]);
  assert.deepEqual(names(l, "tag"), ["#tag"]);
});

test("line styles", () => {
  assert.deepEqual(names("## Head", "heading2"), ["## Head"]);
  assert.deepEqual(names("#nohead", "heading1"), []);
  assert.deepEqual(names("  - [x] done", "taskDone"), ["[x]"]);
  assert.deepEqual(names("  - [x] done", "doneText"), ["done"]);
  assert.deepEqual(names("- [ ] open", "task"), ["[ ]"]);
  assert.deepEqual(names("12. item", "listMark"), ["12. "]);
  assert.deepEqual(names("> > quote", "quote"), ["> > quote"]);
  assert.deepEqual(names("```swift", "fence"), ["```swift"]);
  assert.deepEqual(names("**x**", "codeBlock"), []);
  assert.deepEqual(runs("**x**", true), [[0, 5, "codeBlock"]]);
});

test("the Markdown characters", () => {
  assert.deepEqual(names("## A **b** [c](https://x.y/z) `d`", "syntax"), ["## ", "**", "**", "[", "](https://x.y/z)", "`", "`"]);
  assert.deepEqual(names("> quote", "syntax"), ["> "]);
  assert.deepEqual(names("See also [[Reading list]]. #travel #2027", "syntax"), ["[[", "]]"]);
  assert.deepEqual(names("See also [[Reading list]]. #travel #2027", "tag"), ["#travel", "#2027"]);
});

test("tables", () => {
  assert.deepEqual(names("| a | **b** |", "tableRow"), ["| a | **b** |"]);
  assert.deepEqual(names("| a | **b** |", "syntax"), ["|", "|", "**", "**", "|"]);
  assert.deepEqual(names("|---|:-:|", "tableRule"), ["|---|:-:|"]);
});

test("the fence index", () => {
  const text = "a\n```\ncode\n```\nb";
  const starts = fences(text);
  assert.deepEqual(starts, [2, 11]);
  assert.ok(inFence(starts, 6) && !inFence(starts, 15) && !inFence(starts, 0));
  assert.deepEqual(fences("   ```\n    ```\n``"), [0]);
});
