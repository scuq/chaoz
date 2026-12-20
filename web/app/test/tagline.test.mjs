// The tag line of a note (F075).
import { test } from "node:test";
import assert from "node:assert/strict";
import { isTagLine, tagLineOf, cleanTag, addTag, removeTag, applyChange } from "../src/lib/tagline.js";

test("tag line: which line is one", () => {
  assert.ok(isTagLine("#home #work/projects  #2027 "));
  assert.ok(!isTagLine(""));
  assert.ok(!isTagLine("# Heading"));
  assert.ok(!isTagLine("#home and text"));
  assert.ok(!isTagLine("#-dash"));
  assert.ok(!isTagLine("#E05252") && !isTagLine("#ai #141414"), "a colour code is no tag (ADR-046)");
  assert.equal(cleanTag("E05252"), null);
  assert.deepEqual(tagLineOf("Trip\n#home #Travel\nbody"), { from: 5, to: 18, tags: ["home", "Travel"] });
  assert.equal(tagLineOf("Trip\nbody #home"), null);
  assert.equal(tagLineOf("#home"), null, "the title is no tag line");
});

test("tag line: clean, add, and remove", () => {
  assert.equal(cleanTag(" ##Area/Project "), "Area/Project");
  assert.equal(cleanTag("two words"), "two-words");
  assert.equal(cleanTag("#"), null);
  assert.equal(cleanTag("-x"), null);
  const run = (text, c) => (c ? applyChange(text, c) : null);
  assert.equal(run("Trip", addTag("Trip", "home")), "Trip\n#home");
  assert.equal(run("Trip\nbody", addTag("Trip\nbody", "home")), "Trip\n#home\nbody");
  assert.equal(run("Trip\n#home \nbody", addTag("Trip\n#home \nbody", "work")), "Trip\n#home #work \nbody");
  assert.equal(addTag("Trip\n#Home", "home"), null, "the case does not count");
  const two = "Trip\n#home #work\nbody";
  const c = removeTag(two, "HOME");
  assert.equal(run(two, c), "Trip\n#work\nbody");
  assert.equal(applyChange(run(two, c), { at: c.at, delete: c.insert.length, insert: c.removed }), two, "removed gives the undo");
  const one = "Trip\n#work\nbody";
  const d = removeTag(one, "work");
  assert.equal(run(one, d), "Trip\nbody");
  assert.equal(applyChange("Trip\nbody", { at: d.at, delete: d.insert.length, insert: d.removed }), one);
  assert.equal(removeTag(one, "home"), null);
  assert.equal(removeTag("Trip\nbody #work", "work"), null, "a tag in the text stays");
});
