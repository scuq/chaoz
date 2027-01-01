// The game data of nyx24 (F123, F124, ADR-050): the blocks ```nyx24 of a profile note and the
// captures of an inbox note. The reader follows core/src/gamedata.rs, so that the view and the
// agents read the same values. The check of the schema is in the core (`gameCheck` of the
// worker); this file only reads and writes.

export const FENCE = "```nyx24";
export const CAPTURE_FENCE = "```nyx24-capture";
export const SECTIONS = ["Character", "Build goal", "Equipped", "Inventory", "Skills", "Paragon", "History"];
/// The equipped slots in the order of the grid, with their labels.
export const SLOTS = [
  ["helm", "Helm"],
  ["chest", "Chest"],
  ["gloves", "Gloves"],
  ["pants", "Pants"],
  ["boots", "Boots"],
  ["amulet", "Amulet"],
  ["ring1", "Ring 1"],
  ["ring2", "Ring 2"],
  ["weapon", "Weapon"],
  ["offhand", "Off-hand"],
  ["weapon2", "Weapon 2"],
  ["weapon3", "Weapon 3"],
];
export const RARITIES = ["common", "magic", "rare", "legendary", "unique", "mythic"];
/// A capture that expires in less than this shows as "expires soon".
export const SOON_MS = 2 * 24 * 3600 * 1000;

/// The JSON text of each block ```nyx24 of a text, with its start. A block ```nyx24-capture is
/// no block of a profile.
export function blocks(text) {
  const out = [];
  let at = 0;
  for (;;) {
    const start = text.indexOf(FENCE, at);
    if (start < 0) return out;
    const after = text.slice(start + FENCE.length);
    const lineEnd = after.indexOf("\n") < 0 ? after.length : after.indexOf("\n");
    at = start + FENCE.length;
    if ((start > 0 && text[start - 1] !== "\n") || after.slice(0, lineEnd).trim()) continue;
    const body = after.slice(Math.min(lineEnd + 1, after.length));
    const end = body.indexOf("\n```") < 0 ? body.length : body.indexOf("\n```");
    out.push({ start, body: body.slice(0, end) });
    at = start + FENCE.length + lineEnd + 1 + end;
  }
}

/// The first block of a text as an object with a type, or null.
export function block(text) {
  const b = blocks(text)[0];
  if (!b) return null;
  try {
    const v = JSON.parse(b.body.trim());
    return v && typeof v === "object" && !Array.isArray(v) && typeof v.type === "string" ? v : null;
  } catch {
    return null;
  }
}

/// The text of an item of a profile: the title line and the block, as the agents write it.
export function blockText(title, data) {
  return `${title.trim() || data.name || data.board || data.class || "Item"}\n${FENCE}\n${JSON.stringify({ v: 1, ...data })}\n\`\`\``;
}

const firstLine = (text) => text.split("\n")[0].replace(/^#+\s*/, "").trim();

/// One entry of a section: the node, its title, and its data (null for a block that is not valid).
const entry = (node) => ({ node, title: firstLine(node.text), data: block(node.text) });

/// The sections of a profile note and their entries. `equipped` maps a slot to the last item of
/// that slot, as the core keeps one; `bySlot` gives the items of each slot in Inventory and History.
export function profile(note) {
  const sections = {};
  for (const child of note.children) {
    const name = SECTIONS.find((s) => s.toLowerCase() === firstLine(child.text).toLowerCase());
    if (name && !sections[name]) sections[name] = child;
  }
  const list = (name) => (sections[name]?.children ?? []).map(entry);
  const character = list("Character").find((e) => e.data?.type === "character")?.data ?? null;
  const goal = list("Build goal").find((e) => e.data?.type === "goal") ?? null;
  const equipped = {};
  const invalid = [];
  for (const e of list("Equipped")) {
    if (e.data?.type === "item") equipped[e.data.slot] = e;
    else invalid.push(e);
  }
  const inventory = list("Inventory");
  const history = list("History");
  const skills = list("Skills").filter((e) => e.data?.type === "skill");
  const bar = skills.filter((e) => e.data.kind !== "passive" && e.data.kind !== "key_passive").sort((a, b) => (a.data.bar ?? 99) - (b.data.bar ?? 99));
  const bySlot = (slot) => ({
    history: history.filter((e) => e.data?.type === "item" && e.data.slot === slot),
    inventory: inventory.filter((e) => e.data?.type === "item" && e.data.slot === slot),
  });
  return {
    sections,
    character,
    goal,
    equipped,
    invalid,
    inventory,
    history,
    bar,
    passives: skills.filter((e) => e.data.kind === "passive"),
    keyPassive: skills.find((e) => e.data.kind === "key_passive") ?? null,
    paragon: list("Paragon").filter((e) => e.data?.type === "paragon").sort((a, b) => (a.data.order ?? 99) - (b.data.order ?? 99)),
    bySlot,
  };
}

/// The rows of a compare of two items: each affix text with the value of each, and the change.
export function compare(now, old) {
  const values = (d) => new Map([...(d?.implicits ?? []), ...(d?.affixes ?? []), ...(d?.tempers ?? [])].map((a) => [a.text, a]));
  const a = values(now);
  const b = values(old);
  const rows = [];
  for (const text of new Set([...a.keys(), ...b.keys()])) {
    const x = a.get(text);
    const y = b.get(text);
    const delta = typeof x?.value === "number" && typeof y?.value === "number" ? Math.round((x.value - y.value) * 100) / 100 : null;
    rows.push({ text, now: x?.value ?? (x ? "✓" : null), old: y?.value ?? (y ? "✓" : null), delta, greater: !!x?.greater });
  }
  if (typeof now?.item_power === "number" || typeof old?.item_power === "number") {
    const d = typeof now?.item_power === "number" && typeof old?.item_power === "number" ? now.item_power - old.item_power : null;
    rows.unshift({ text: "Item power", now: now?.item_power ?? null, old: old?.item_power ?? null, delta: d, greater: false });
  }
  return rows;
}

const expiresLine = /!\[[^\]]*\]\(att:([a-f0-9]{64})\) \(expires (\d{4})-(\d\d)-(\d\d) (\d\d):(\d\d) UTC\)/i;

/// The meta of a capture: the JSON of its block ```nyx24-capture, or null.
export function captureMeta(text) {
  const at = text.indexOf(CAPTURE_FENCE);
  if (at < 0) return null;
  const rest = text.slice(at + CAPTURE_FENCE.length);
  const end = rest.indexOf("\n```");
  try {
    return JSON.parse(rest.slice(0, end < 0 ? rest.length : end).trim());
  } catch {
    return null;
  }
}

/// The captures of an inbox note: the node, the title, the image hash, the time it expires, the
/// meta, and the state: "parsed" (done), "soon" (expires in less than two days), or "pending".
export function captures(note, now = Date.now()) {
  return note.children
    .filter((node) => node.text.trim())
    .map((node) => {
      const m = node.text.match(expiresLine);
      const expires = m ? Date.UTC(+m[2], +m[3] - 1, +m[4], +m[5], +m[6]) : null;
      const state = node.state === "done" ? "parsed" : expires !== null && expires - now < SOON_MS ? "soon" : "pending";
      return { node, title: firstLine(node.text), hash: m ? m[1].toLowerCase() : null, expires, meta: captureMeta(node.text), state };
    });
}

/// The kind of a profile note or an inbox note from its tags: "profile", "inbox", or null.
export function gameKind(tags) {
  const t = tags.map((x) => x.toLowerCase());
  if (t.some((x) => x === "nyx24/profile" || x.startsWith("nyx24/profile/"))) return "profile";
  if (t.some((x) => x === "nyx24/inbox" || x.startsWith("nyx24/inbox/"))) return "inbox";
  return null;
}

/// The days of a capture after Keep, as the default of add_captures.
export const KEEP_DAYS = 14;

/// "YYYY-MM-DD HH:MM" in UTC, as the core writes a time.
function minute(ms) {
  const d = new Date(ms);
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getUTCFullYear()}-${p(d.getUTCMonth() + 1)}-${p(d.getUTCDate())} ${p(d.getUTCHours())}:${p(d.getUTCMinutes())}`;
}

/// The text of a capture with a new time to expire: `ms` in UTC, to the minute.
export function keepText(text, ms) {
  return text.replace(/(\]\(att:[a-f0-9]{64}\) \(expires )\d{4}-\d\d-\d\d \d\d:\d\d( UTC\))/i, `$1${minute(ms)}$2`);
}

/// The time of now for the field `replaced`: "YYYY-MM-DD HH:MM UTC".
export const utcMinute = (ms = Date.now()) => `${minute(ms)} UTC`;

const common = ["Maximum Life", "Armor", "All Resistance", "Strength", "Intelligence", "Willpower", "Dexterity", "Cooldown Reduction", "Resource Generation"];
/// Suggestions for the affix field of the form, by slot. The field also takes free text.
export const AFFIX_SUGGESTIONS = {
  helm: [...common, "Lucky Hit Chance", "Ranks to a skill"],
  chest: [...common, "Damage Reduction", "Damage Reduction from Close Enemies"],
  gloves: [...common, "Attack Speed", "Critical Strike Chance", "Lucky Hit Chance", "Ranks to a skill"],
  pants: [...common, "Damage Reduction", "Potion Healing"],
  boots: [...common, "Movement Speed", "Ranks to a passive"],
  amulet: [...common, "Movement Speed", "Ranks to a passive", "Damage Reduction"],
  ring1: [...common, "Critical Strike Chance", "Critical Strike Damage", "Vulnerable Damage", "Attack Speed", "Lucky Hit Chance"],
  ring2: [...common, "Critical Strike Chance", "Critical Strike Damage", "Vulnerable Damage", "Attack Speed", "Lucky Hit Chance"],
  weapon: [...common, "Critical Strike Damage", "Vulnerable Damage", "Overpower Damage", "Core Skill Damage", "Ranks to a skill"],
  offhand: [...common, "Critical Strike Chance", "Lucky Hit Chance", "Cooldown Reduction"],
  weapon2: [...common, "Critical Strike Damage", "Vulnerable Damage", "Overpower Damage"],
  weapon3: [...common, "Critical Strike Damage", "Vulnerable Damage", "Overpower Damage"],
};
