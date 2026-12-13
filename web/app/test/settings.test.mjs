// The settings of the web client and the texts of its AI endpoints (F064), with the cases of
// the app (EndpointText).
import { test } from "node:test";
import assert from "node:assert/strict";
import { clean, load, save, cssValues, DEFAULTS } from "../src/lib/settings.js";
import { scopeText, rightsText, endpointSpec, endpointForm, callLine } from "../src/lib/endpoints.js";

const memory = () => {
  const m = new Map();
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => m.set(k, String(v)) };
};

test("settings: the defaults, the limits, and the full width", () => {
  assert.deepEqual(clean(undefined), { ...DEFAULTS });
  assert.deepEqual(clean({ theme: "neon", fontSize: 99, lineHeight: 0.2, lineWidth: 10 }), { theme: "system", font: "lexend", fontSize: 28, lineHeight: 1, lineWidth: 40 });
  assert.deepEqual(clean({ theme: "dark", fontSize: "14", lineHeight: 1.234, lineWidth: null }), { theme: "dark", font: "lexend", fontSize: 14, lineHeight: 1.25, lineWidth: null });
  const s = memory();
  assert.deepEqual(load(s), { ...DEFAULTS });
  save({ theme: "light", fontSize: 18, lineHeight: 1.6, lineWidth: null }, s);
  assert.deepEqual(load(s), { theme: "light", font: "lexend", fontSize: 18, lineHeight: 1.6, lineWidth: null });
  s.setItem("chaoz-settings", "not json");
  assert.deepEqual(load(s), { ...DEFAULTS });
});

test("settings: F090, the full width is the default, also for the old stored default of 72", () => {
  assert.equal(DEFAULTS.lineWidth, null);
  const s = memory();
  s.setItem("chaoz-settings", JSON.stringify({ theme: "dark", fontSize: 16, lineHeight: 1.5, lineWidth: 72 }));
  assert.equal(load(s).lineWidth, null);
  s.setItem("chaoz-settings", JSON.stringify({ theme: "dark", lineWidth: 90 }));
  assert.equal(load(s).lineWidth, 90);
  save({ ...DEFAULTS, lineWidth: 72 }, s);
  assert.equal(load(s).lineWidth, 72, "a column that the user chose after F090 stays");
});

test("settings: the CSS values give the look of the client before settings", () => {
  assert.deepEqual(cssValues({ ...DEFAULTS, lineWidth: 72 }), { "--note-font": '"Lexend", system-ui, sans-serif', "--reading-size": "16px", "--reading-height": "1.5", "--reading-width": "36em", "--page-margin": "24px", "--outline-width": "44em" });
  assert.equal(cssValues(DEFAULTS)["--reading-width"], "none");
  assert.equal(cssValues(DEFAULTS)["--page-margin"], "clamp(24px, 6vw, 96px)");
});

test("endpoints: the scope, the rights, and the form", () => {
  assert.equal(scopeText({ scope: "all", shared: false }), "All notes");
  assert.equal(scopeText({ scope: "tag", tag: "work", shared: true }), "#work + shared");
  assert.equal(scopeText({ scope: "notes", notes: ["a", "b"], shared: false }), "2 notes");
  assert.equal(rightsText({ write: false, create: false, ends_ms: null }), "read");
  assert.equal(rightsText({ write: true, create: true, ends_ms: 5 }), "read, write, create, ends");
  const form = { name: " Claude ", scope: "all", tag: "", openNote: null, shared: false, write: true, create: false, ends: null };
  assert.deepEqual(endpointSpec(form), { spec: { name: "Claude", scope: "all", shared: false, write: true, create: false, ends_ms: 0, mark: "" } });
  assert.equal(endpointSpec({ ...form, name: " " }).error, "Type a name for the endpoint.");
  assert.equal(endpointSpec({ ...form, scope: "tag", tag: "#" }).error, "Type the tag of the notes.");
  assert.deepEqual(endpointSpec({ ...form, scope: "tag", tag: "#work" }).spec.tag, "work");
  assert.equal(endpointSpec({ ...form, scope: "notes" }).error, "Open a note first.");
  assert.deepEqual(endpointSpec({ ...form, scope: "notes", openNote: "n1", ends: new Date(1000) }).spec, { name: "Claude", scope: "notes", notes: ["n1"], shared: false, write: true, create: false, ends_ms: 1000, mark: "" });
});

test("endpoints: F083, the form of an endpoint that the user changes, with the mark tag", () => {
  const ep = { name: "GPT", scope: "notes", tag: null, notes: ["a", "b"], shared: true, write: true, create: false, ends_ms: null, mark: "ai-assisted" };
  assert.equal(rightsText(ep), "read, write, marks #ai-assisted");
  const form = endpointForm(ep);
  assert.deepEqual(form, { name: "GPT", scope: "kept", tag: "", keptNotes: ["a", "b"], shared: true, write: true, create: false, ends: null, mark: "ai-assisted" });
  assert.deepEqual(endpointSpec({ ...form, openNote: "x", ends: null }).spec, { name: "GPT", scope: "notes", notes: ["a", "b"], shared: true, write: true, create: false, ends_ms: 0, mark: "ai-assisted" });
  assert.equal(endpointSpec({ ...form, ends: null, mark: "ai assisted" }).error, "The mark tag is one word with no space.");
  assert.equal(endpointSpec({ ...form, ends: null, mark: " #ai " }).spec.mark, "ai");
  assert.equal(endpointForm({ ...ep, scope: "tag", tag: "ai", notes: [] }).scope, "tag");
});

test("endpoints: a line of the log with the title of the note", () => {
  const at = new Date(2026, 11, 7, 9, 5, 3).getTime();
  assert.equal(callLine({ at_ms: at, tool: "read_note", note: "n1" }, () => "Plan"), "2026-12-07 09:05:03  read_note  Plan");
  assert.equal(callLine({ at_ms: at, tool: "read_note", note: "n2" }, () => undefined), "2026-12-07 09:05:03  read_note  n2");
  assert.equal(callLine({ at_ms: at, tool: "list_notes", note: null }, () => "x"), "2026-12-07 09:05:03  list_notes");
});

test("the font of the text (F071)", () => {
  assert.equal(clean({ font: "serif" }).font, "serif");
  assert.equal(clean({ font: "comic" }).font, "lexend");
  assert.equal(clean({ font: "atkinson" }).font, "atkinson");
  assert.equal(clean({ font: "plex" }).font, "plex");
  assert.match(cssValues({ ...DEFAULTS })["--note-font"], /^"Lexend"/);
  assert.match(cssValues({ ...DEFAULTS, font: "atkinson" })["--note-font"], /^"Atkinson Hyperlegible Next"/);
  assert.match(cssValues({ ...DEFAULTS, font: "plex" })["--note-font"], /^"IBM Plex Sans"/);
  assert.match(cssValues({ ...DEFAULTS, font: "system" })["--note-font"], /^-apple-system/);
  assert.match(cssValues({ ...DEFAULTS, font: "serif" })["--note-font"], /^ui-serif/);
});

test("settings: ADR-045, the old stored default Atkinson becomes Lexend once, a later choice stays", () => {
  const s = memory();
  s.setItem("chaoz-settings", JSON.stringify({ theme: "dark", font: "atkinson", fontSize: 16, lineHeight: 1.5, lineWidth: null, v: 2 }));
  assert.equal(load(s).font, "lexend");
  s.setItem("chaoz-settings", JSON.stringify({ font: "plex", v: 2 }));
  assert.equal(load(s).font, "plex");
  save({ ...DEFAULTS, font: "atkinson" }, s);
  assert.equal(load(s).font, "atkinson");
});
