import assert from "node:assert/strict";
import { test } from "node:test";
import { Outline } from "../src/lib/outline.js";
import { block, blockText, blocks, captures, compare, gameKind, profile } from "../src/lib/gamedata.js";

// The text of a ring as add_item of an agent keeps it (mcp/tests/tools.rs).
const ring = (name, value, extra = {}) =>
  `${name}\n\`\`\`nyx24\n${JSON.stringify({ v: 1, type: "item", slot: "ring1", name, rarity: "legendary", item_power: 925, affixes: [{ text: "+X% Critical Strike Chance", value, min: 8, max: 14, greater: true }], aspect: { name: "Aspect of Control" }, ...extra })}\n\`\`\``;

test("the view reads the same values as the agent", () => {
  const text = ring("Band of Ember", 12.5);
  assert.equal(blocks(text).length, 1);
  const b = block(text);
  assert.equal(b.affixes[0].value, 12.5);
  assert.equal(b.affixes[0].greater, true);
  assert.equal(b.aspect.name, "Aspect of Control");
  // A capture block is no block of a profile, and a broken block reads as null.
  assert.equal(blocks("x\n```nyx24-capture\n{}\n```").length, 0);
  assert.equal(block("x\n```nyx24\n{bad\n```"), null);
  // The form writes the form of the agent.
  const written = blockText("Band of Ember", { type: "item", slot: "ring1", name: "Band of Ember", rarity: "legendary", item_power: 925, affixes: [{ text: "+X% Critical Strike Chance", value: 12.5, min: 8, max: 14, greater: true }], aspect: { name: "Aspect of Control" } });
  assert.deepEqual(block(written), b);
});

test("a profile gives the slots, the skills, and a compare with History", () => {
  const skill = (name, kind, bar) => `${name}\n\`\`\`nyx24\n${JSON.stringify({ type: "skill", name, kind, rank: 5, bar })}\n\`\`\``;
  const outline = new Outline([
    ["note", "", "Sorc: Lyra #nyx24/profile"],
    ["c", "note", "Character"],
    ["c1", "c", `Lyra\n\`\`\`nyx24\n${JSON.stringify({ type: "character", class: "sorcerer", level: 60, world_tier: 4 })}\n\`\`\``],
    ["e", "note", "Equipped"],
    ["r", "e", ring("Ring of Frost", 9, { item_power: 900 })],
    ["bad", "e", "Broken\n```nyx24\n{\n```"],
    ["i", "note", "Inventory"],
    ["r3", "i", ring("Spare Ring", 11)],
    ["s", "note", "Skills"],
    ["s2", "s", skill("Frost Nova", "active", 2)],
    ["s1", "s", skill("Fireball", "active", 1)],
    ["p1", "s", skill("Glass Cannon", "passive")],
    ["k", "s", skill("Avalanche", "key_passive")],
    ["h", "note", "History"],
    ["old", "h", ring("Band of Ember", 12.5, { replaced: "2027-01-01 10:00 UTC" })],
  ], async () => []);
  const p = profile(outline.note);
  assert.equal(p.character.class, "sorcerer");
  assert.equal(p.equipped.ring1.title, "Ring of Frost");
  assert.equal(p.invalid[0].title, "Broken");
  assert.deepEqual(p.bar.map((e) => e.title), ["Fireball", "Frost Nova"]);
  assert.deepEqual(p.passives.map((e) => e.title), ["Glass Cannon"]);
  assert.equal(p.keyPassive.title, "Avalanche");
  const { history, inventory } = p.bySlot("ring1");
  assert.equal(history[0].title, "Band of Ember");
  assert.equal(inventory[0].title, "Spare Ring");
  const rows = compare(p.equipped.ring1.data, history[0].data);
  assert.deepEqual(rows[0], { text: "Item power", now: 900, old: 925, delta: -25, greater: false });
  assert.equal(rows[1].delta, -3.5);
});

test("the captures of an inbox have their state", () => {
  const hash = "ab".repeat(32);
  const cap = (time) => `Capture: item 00:01\n![capture](att:${hash}) (expires ${time} UTC)\n\`\`\`nyx24-capture\n{"phash":"ff","kind":"item"}\n\`\`\``;
  const outline = new Outline([
    ["note", "", "Inbox #nyx24/inbox"],
    ["a", "note", cap("2027-01-15 00:00"), "done"],
    ["b", "note", cap("2027-01-02 00:00")],
    ["c", "note", cap("2027-01-15 00:00")],
    ["gone", "note", ""],
  ], async () => []);
  const list = captures(outline.note, Date.UTC(2027, 0, 1));
  assert.deepEqual(list.map((c) => c.state), ["parsed", "soon", "pending"]);
  assert.equal(list[0].hash, hash);
  assert.equal(list[0].meta.kind, "item");
  assert.equal(gameKind(["nyx24/Profile"]), "profile");
  assert.equal(gameKind(["nyx24/inbox"]), "inbox");
  assert.equal(gameKind(["nyx24/d4"]), null);
});
