// The outline benchmarks of principle 1 in real browsers (F058): an outline of 10,000 items, with
// real key events. A structure command with its layout is under 16 ms at p99, and the open of
// the outline until its frame is under 50 ms. The outline is that of OutlineModel.generate of the app:
// 100 topics, each with 9 items with 10 items each.
// Usage: node test/bench-outline.mjs [--browsers chrome,firefox,webkit]
import { chromium, firefox, webkit } from "playwright";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { start } from "./serve.mjs";

const arg = (n, d) => {
  const i = process.argv.indexOf(n);
  return i > 0 ? process.argv[i + 1] : d;
};
const names = arg("--browsers", "chrome,firefox,webkit").split(",");
const engines = { chrome: [chromium, { channel: "chrome" }], firefox: [firefox, {}], webkit: [webkit, {}] };
const pct = (v, p) => [...v].sort((a, b) => a - b)[Math.round((v.length - 1) * p)];
const ms = (x) => x.toFixed(1).padStart(6);
const mod = process.platform === "darwin" ? "Meta" : "Control";

/// The steps of outline_edit that make the outline below the note `note`.
function steps(note) {
  let rng = 7n;
  const next = () => {
    rng = (rng * 6364136223846793005n + 1442695040888963407n) & 0xffffffffffffffffn;
    return Number(rng >> 33n);
  };
  const words = ["order", "chaos", "note", "draft", "idea", "plan", "ticket", "graz", "milk", "review", "outline", "thought", "fragment", "clarity", "noir", "city", "rain", "light", "item", "list"];
  const text = () => {
    const n = next() % 20 === 0 ? 40 : 2 + (next() % 6);
    return Array.from({ length: n }, () => words[next() % words.length]).join(" ");
  };
  const out = [];
  for (let t = 0; t < 100; t++) {
    const top = out.length;
    out.push(["create", "last", note, `Topic ${t + 1}: ${text()}`, ""]);
    for (let m = 0; m < 9; m++) {
      const mid = out.length;
      out.push(["create", "last", `$${top}`, text(), ""]);
      for (let k = 0; k < 10; k++) out.push(["create", "last", `$${mid}`, text(), ""]);
    }
  }
  return out;
}

const broken = [];
for (const name of names) {
  const [engine, opts] = engines[name];
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), `chaoz-outline-${name}-`));
  const { server, port } = await start();
  const ctx = await engine.launchPersistentContext(profile, { ...opts, headless: true, viewport: { width: 1280, height: 800 } });
  await ctx.addInitScript(() => {
    // The test types into the notes that it opens: no read mode.
    if (localStorage.getItem("chaoz-read-mode") === null) localStorage.setItem("chaoz-read-mode", "0");
    StorageManager.prototype.persist = async () => true;
    StorageManager.prototype.persisted = async () => true;
  });
  console.log(`\n=== ${name} ${ctx.browser()?.version() ?? ""} ===`);
  const row = (label, median, gate, budget, more = "") => {
    const ok = gate <= budget;
    if (!ok) broken.push(`${name}: ${label}`);
    console.log(`${label.padEnd(44)} median ${ms(median)} ms  gate ${ms(gate)} ms  budget ${ms(budget)} ms  ${ok ? "pass" : "FAIL"}${more}`);
  };
  try {
    const page = await ctx.newPage();
    page.on("pageerror", (e) => broken.push(`${name}: ${e.message}`));
    await page.goto(`http://127.0.0.1:${port}/app/?test`);
    await page.waitForSelector("html[data-ready]", { state: "attached", timeout: 30000 });
    const small = await page.evaluate(() => chaoz.call("create", "A small note"));
    const id = await page.evaluate(() => chaoz.call("create", "Outline of 10000 items"));
    const made = await page.evaluate(async ([id, s]) => {
      const t = performance.now();
      await chaoz.call("outlineEdit", s);
      await chaoz.refresh();
      return performance.now() - t;
    }, [id, steps(id)]);
    console.log(`outline of 10,000 items made in ${(made / 1000).toFixed(1)} s`);

    const frames = [];
    for (let i = 0; i < 7; i++) {
      await page.evaluate((s) => chaoz.open(s), small);
      const t = await page.evaluate((id) => chaoz.open(id), id);
      if (i > 0) frames.push(t.frame);
    }
    const shown = await page.evaluate(() => chaoz.outline());
    const fine = shown.rows === 10001 && shown.drawn < 120;
    row("open the outline", pct(frames, 0.5), Math.max(...frames), 50, `  ${shown.rows} rows, ${shown.drawn} in the page${fine ? "" : "  WRONG"}`);
    if (!fine) broken.push(`${name}: the outline shows ${shown.rows} rows with ${shown.drawn} in the page`);

    const settle = () => page.evaluate(() => new Promise((ok) => requestAnimationFrame(() => setTimeout(ok, 0))));
    const press = async (key, n = 1) => {
      for (let i = 0; i < n; i++) {
        await page.keyboard.press(key);
        await settle();
      }
    };
    await page.evaluate(() => chaoz.outlineTimes());
    // An item in the first topic, with siblings above and below it.
    await press("ArrowDown", 3);
    for (let i = 0; i < 40; i++) {
      await press("Tab");
      await press("Shift+Tab");
      await press(`${mod}+Shift+ArrowDown`);
      await press(`${mod}+Shift+ArrowUp`);
      // Return adds an item and edits it; Escape removes it while it is empty.
      await press("Enter");
      await press("Escape");
    }
    // The branch of a topic, 100 items, moves down and up.
    await press("ArrowLeft", 2);
    for (let i = 0; i < 20; i++) {
      await press(`${mod}+Shift+ArrowDown`);
      await press(`${mod}+Shift+ArrowUp`);
    }
    // Split and merge in the edit, and an arrow to the next item.
    await press("ArrowDown", 2);
    await press("F2");
    await press("ArrowLeft", 3);
    for (let i = 0; i < 40; i++) {
      await press("Alt+Enter");
      await press("Backspace");
    }
    await press("ArrowDown", 40);
    await press("Escape");
    // Collapse and expand a topic.
    await press("ArrowLeft");
    await press("ArrowLeft", 1);
    for (let i = 0; i < 20; i++) {
      await press("ArrowLeft");
      await press("ArrowRight");
    }
    // Collapse to depth 1 and expand all, and a selection of all 10,001 rows (F059).
    for (let i = 0; i < 20; i++) {
      await press("1");
      await press("0");
    }
    for (let i = 0; i < 10; i++) {
      await press(`${mod}+a`);
      await press("Escape");
      await press("j");
    }
    await settle();
    const times = await page.evaluate(() => chaoz.outlineTimes());
    const by = new Map();
    for (const t of times) by.set(t.name, [...(by.get(t.name) ?? []), t]);
    for (const label of ["indent", "outdent", "move down", "move up", "add", "escape", "split", "merge", "arrow to the next item", "collapse to depth 1", "expand all", "selectAll"]) {
      const s = by.get(label) ?? [];
      if (!s.length) {
        broken.push(`${name}: no samples of ${label}`);
        console.log(`${label.padEnd(44)} NO SAMPLES`);
        continue;
      }
      // The gate is the work with its layout, as for a key in the editor (bench-editor.mjs). The
      // frame waits for the next refresh of the screen too.
      const w = s.map((x) => x.work);
      row(`${label} (${s.length})`, pct(w, 0.5), pct(w, 0.99), 16, `  to the frame ${ms(pct(s.map((x) => x.frame), 0.5))} ms`);
    }
    // The store has the outline of the page.
    await page.evaluate(() => chaoz.idle());
    const same = await page.evaluate(async (id) => {
      const snap = chaoz.outline();
      await new Promise((ok) => setTimeout(ok, 300));
      const rows = JSON.parse(await chaoz.call("outline", id));
      const lines = [];
      const kids = new Map();
      for (const r of rows.slice(1)) kids.set(r[1], [...(kids.get(r[1]) ?? []), r]);
      const walk = (p, d) => (kids.get(p) ?? []).forEach((r) => (lines.push(`${"  ".repeat(d)}${r[3] ? `[${r[3]}] ` : ""}${r[2]}`), walk(r[0], d + 1)));
      walk(id, 0);
      return JSON.stringify(lines) === JSON.stringify(snap.lines) ? "" : `store ${lines.length} lines, page ${snap.lines.length}`;
    }, id);
    console.log(`${"the store has the outline of the page".padEnd(44)} ${same ? `FAIL ${same}` : "pass"}`);
    if (same) broken.push(`${name}: the store differs from the page: ${same}`);
  } catch (e) {
    broken.push(`${name}: ${e.message.split("\n")[0]}`);
    console.log(`FAILED: ${e.message.split("\n")[0]}`);
  } finally {
    await ctx.close();
    server.close();
    server.closeAllConnections?.();
    fs.rmSync(profile, { recursive: true, force: true });
  }
}
if (broken.length) {
  console.log(`\n${broken.length} benchmark(s) broke the budget:\n  ${broken.join("\n  ")}`);
  process.exit(1);
}
console.log("\nAll budgets pass.");
