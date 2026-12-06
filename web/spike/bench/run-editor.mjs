// Spike F047: measures CodeMirror 6 on the note of 100,000 words in real browsers, with real
// key events. Usage: node run-editor.mjs [--browsers chrome,firefox,webkit]
import { chromium, firefox, webkit } from "playwright";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { start } from "./serve.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const arg = (n, d) => {
  const i = process.argv.indexOf(n);
  return i > 0 ? process.argv[i + 1] : d;
};
const names = arg("--browsers", "chrome,firefox,webkit").split(",");
const engines = { chrome: [chromium, { channel: "chrome" }], firefox: [firefox, {}], webkit: [webkit, {}] };
const { server, port } = await start();
const all = {};
const pct = (v, p) => [...v].sort((a, b) => a - b)[Math.round((v.length - 1) * p)];
const ms = (x) => x.toFixed(1).padStart(6);

for (const name of names) {
  console.log(`\n=== ${name} ===`);
  const [engine, opts] = engines[name];
  const browser = await engine.launch({ ...opts, headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    page.on("pageerror", (e) => console.error("  page error:", e.message));
    await page.goto(`http://127.0.0.1:${port}/editor/`);
    await page.waitForFunction(() => window.spike);
    const info = await page.evaluate(() => spike.info());
    console.log(`version ${browser.version()}, note of ${info.words} words, ${info.chars} characters`);
    const r = (all[name] = { version: browser.version(), info });
    const middle = Math.floor(info.chars / 2);
    const inLong = info.longAt + 6000;

    // One key with a real key event, then the frame of its update.
    const key = async (k) => {
      const done = page.evaluate(() => Promise.race([spike.armed(), new Promise((_, no) => setTimeout(() => no(new Error("the key made no update")), 5000))]));
      await page.keyboard.press(k);
      await done;
    };
    const keys = async (label, at, k, n) => {
      await page.evaluate((at) => spike.cursor(at), at);
      for (let i = 0; i < n; i++) await key(k);
      const s = await page.evaluate(() => spike.take());
      const work = s.map((x) => x.work);
      const fr = s.map((x) => x.frame);
      console.log(`  ${label.padEnd(44)} work median ${ms(pct(work, 0.5))} p99 ${ms(pct(work, 0.99))} max ${ms(pct(work, 1))} ms | to the frame median ${ms(pct(fr, 0.5))} p99 ${ms(pct(fr, 0.99))} ms`);
      return { work_median: pct(work, 0.5), work_p99: pct(work, 0.99), work_max: pct(work, 1), frame_median: pct(fr, 0.5), frame_p99: pct(fr, 0.99), n: s.length };
    };

    for (const hide of [false, true]) {
      console.log(` hide Markdown characters: ${hide ? "on" : "off"}`);
      const c = (r[hide ? "hide_on" : "hide_off"] = {});
      for (const [label, at] of [["open at the start", 0], ["open in the middle", middle], ["open at 90%", Math.floor(info.chars * 0.9)]]) {
        const runs = [];
        for (let i = 0; i < 7; i++) runs.push(await page.evaluate((o) => spike.open(o), { hide, at }));
        const last = runs[runs.length - 1];
        const f = (k) => pct(runs.slice(1).map((x) => x[k]), 0.5);
        const worst = Math.max(...runs.slice(1).map((x) => x.first));
        console.log(`  ${label.padEnd(44)} editor made ${ms(f("created"))} ms, first frame median ${ms(f("first"))} max ${ms(worst)} ms, second frame ${ms(f("second"))} ms, on screen ${runs.every((x) => x.onScreen)}, styled ${runs.every((x) => x.styled)}, ${last.linesDrawn} lines drawn`);
        c[label] = { created: f("created"), first_frame: f("first"), first_frame_max: worst, second_frame: f("second"), onScreen: runs.every((x) => x.onScreen), styled: runs.every((x) => x.styled) };
      }
      await page.evaluate((o) => spike.open(o), { hide, at: 0 });
      c.parse_all_ms = await page.evaluate(() => spike.parsed());
      console.log(`  ${"syntax tree of the whole note".padEnd(44)} ${ms(c.parse_all_ms)} ms after the open, in the background`);
      await page.evaluate((o) => spike.open(o), { hide, at: info.normalAt + 100 });
      c.key_normal = await keys("a key in a normal paragraph", info.normalAt + 100, "x", 300);
      c.key_long = await keys("a key in the paragraph of 2,000 words", inLong, "x", 300);
      c.down = await keys("Down to the next line", info.normalAt, "ArrowDown", 200);
      c.enter = await keys("Enter in the middle of the note", middle, "Enter", 100);
    }

    // With hidden characters: the text changes only by the typed keys, and Down keeps the x.
    await page.evaluate((o) => spike.open(o), { hide: true, at: inLong });
    const shown = await page.evaluate(() => [spike.hiddenCount(), spike.visibleText()]);
    await page.evaluate((at) => spike.cursor(at), inLong);
    for (let i = 0; i < 20; i++) await key("y");
    const same = await page.evaluate(
      ([at, n]) => {
        const a = spike.text();
        const b = spike.original();
        return a.length === b.length + n && a.slice(0, at) === b.slice(0, at) && a.slice(at + n) === b.slice(at) && a.slice(at, at + n) === "y".repeat(n);
      },
      [inLong, 20],
    );
    await page.evaluate((at) => spike.cursor(at), info.normalAt + 150);
    const x0 = (await page.evaluate(() => spike.state())).x;
    let drift = 0;
    let lines = 0;
    for (let i = 0; i < 60; i++) {
      await key("ArrowDown");
      const s = await page.evaluate(() => spike.state());
      // A line shorter than the column cannot keep the x.
      if (s.lineLength > 60) {
        drift = Math.max(drift, Math.abs(s.x - x0));
        lines++;
      }
    }
    r.checks = { hidden_ranges_on_screen: shown[0], text_same: same, down_x_drift_px: drift, down_lines: lines };
    console.log(` checks: ${shown[0]} hidden ranges on the screen, text changed only by the typed keys: ${same}, Down over ${lines} lines moved the x by ${drift.toFixed(1)} px at most`);
    console.log(` first text on the screen: ${JSON.stringify(shown[1].slice(0, 120))}`);
  } catch (e) {
    console.log(`FAILED: ${e.message.split("\n")[0]}`);
    all[name].error = e.message;
  } finally {
    await browser.close();
  }
}
fs.writeFileSync(path.join(here, "results-editor.json"), JSON.stringify(all, null, 1));
server.close();
