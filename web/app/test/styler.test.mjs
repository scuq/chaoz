// The styler of the web client gives the runs that the styler of the app gives: the cases of
// StylerTests.swift (F006), and more.
import test from "node:test";
import assert from "node:assert/strict";
import { runs, fences, inFence, isRule } from "../src/lib/styler.js";
import { modeOf, tokens } from "../src/lib/highlight.js";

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
  // F106: a reminder mark, with or without a time; a bad time is not part of it.
  assert.deepEqual(names("- [ ] call @2026-12-22 14:30 x @2026-12-23 and @2026-12-24 25:00 a@2026-12-22 @2026-13-01 @2026-12-22x", "due"), ["@2026-12-22 14:30", "@2026-12-23", "@2026-12-24"]);
  // ADR-047: @ai is the mark of an AI todo; @aim and mail@ai are not.
  assert.deepEqual(names("- [ ] @ai rebuild @aim mail@ai @ai", "ai"), ["@ai", "@ai"]);
  // ADR-046: a colour code is not a tag, as in the core.
  assert.deepEqual(names("Crimson #E05252, gray #141414 #fff #13857 #2027 #E05252x", "tag"), ["#13857", "#2027", "#E05252x"]);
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

test("bold and italic together, and horizontal rules (F070)", () => {
  assert.deepEqual(names("a ***b*** c", "strong"), ["***b***"]);
  assert.deepEqual(names("a ***b*** c", "emphasis"), ["***b***"]);
  assert.deepEqual(names("a ___b___ c", "strong"), ["___b___"]);
  assert.deepEqual(names("a ***b*** c", "syntax"), ["***", "***"]);
  for (const l of ["---", "***", "___", " - - -", "*****", "> ---"]) assert.equal(names(l, "rule").length, 1, l);
  for (const l of ["--", "- one", "-- -x", "    ---x", "**bold**"]) assert.equal(names(l, "rule").length, 0, l);
  assert.deepEqual(names("---", "syntax"), ["---"]);
  assert.deepEqual(names("- - -", "listMark"), []);
  assert.ok(isRule("_ _ _") && !isRule("_a_"));
});

test("fences of ~~~ and their pairs (F070)", () => {
  assert.deepEqual(fences("a\n~~~py\nx\n~~~\nb"), [2, 10]);
  // A fence of the other character, or a shorter one, is text in the block.
  assert.deepEqual(fences("````\n```\n~~~\n````"), [0, 13]);
  assert.deepEqual(fences("~~~\n```js\n~~~"), [0, 10]);
  // A closing fence has no info text; a ``` fence has no backtick after it.
  assert.deepEqual(fences("```\n```js\n```"), [0, 10]);
  assert.deepEqual(fences("``` a`b\n```"), [8]);
  assert.deepEqual(names("~~~ python", "fence"), ["~~~ python"]);
  assert.deepEqual(runs("~~~", true, false), [[0, 3, "codeBlock"]]);
});

test("the colors of code (F070)", () => {
  const got = [];
  tokens(modeOf("js"), ["const a = 'b'; // c", "", "f(1)"], (i, a, b, kind) => got.push([i, kind]));
  assert.deepEqual(got.filter(([, k]) => ["keyword", "string", "comment", "number"].includes(k)), [[0, "keyword"], [0, "string"], [0, "comment"], [2, "number"]]);
  assert.ok(modeOf("Python title=x") && modeOf("rs") && modeOf("bash") && modeOf("yaml"));
  assert.equal(modeOf("no-such-language"), null);
  assert.equal(modeOf("constructor"), null);
  assert.equal(modeOf(""), null);
});
