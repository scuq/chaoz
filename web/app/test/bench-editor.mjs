// The editor benchmarks of principle 1 in real browsers (F053): open a note of 100,000 words at
// its start and in the middle, and a key in a paragraph of 2,000 words, with real key events.
// The gate is the worst sample for an open and the p99 for a key, as in the tests of the app.
// Usage: node test/bench-editor.mjs [--browsers chrome,firefox,webkit]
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

/// A Markdown note of 100,000 words: paragraphs of about 60 words with bold, italic, code, and
/// links, a heading before each tenth paragraph, and one paragraph of 2,000 words in the middle.
function note() {
  let seed = 9;
  const r = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let x = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
  const vocabulary = [];
  for (let i = 0; i < 5000; i++) {
    let w = "";
    for (let k = 3 + Math.floor(r() * 6); k > 0; k--) w += String.fromCharCode(97 + Math.floor(r() * 26));
    vocabulary.push(w);
  }
  const word = () => vocabulary[Math.floor(r() * r() * vocabulary.length)];
  const paragraph = (n) => {
    const out = [];
    for (let i = 0; i < n; i++) {
      const x = r();
      const w = word();
      if (x < 0.02) out.push(`**${w} ${word()}**`), i++;
      else if (x < 0.04) out.push(`*${w}*`);
      else if (x < 0.05) out.push("`" + w + "`");
      else if (x < 0.06) out.push(`[${w}](https://example.org/${word()})`);
      else out.push(w);
    }
    return out.join(" ");
  };
  let text = "";
  let n = 0;
  let k = 0;
  let longAt = -1;
  while (n < 100_000) {
    if (k % 10 === 0) text += `${"#".repeat(1 + ((k / 10) % 3))} ${paragraph(4)}\n\n`;
    if (longAt < 0 && n >= 50_000) {
      longAt = text.length;
      text += paragraph(2000) + "\n\n";
      n += 2000;
    }
    text += paragraph(60) + "\n\n";
    n += 60;
    k++;
  }
  return { text, longAt };
}

const big = note();
const broken = [];
for (const name of names) {
  const [engine, opts] = engines[name];
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), `chaoz-editor-${name}-`));
  const { server, port } = await start();
  const ctx = await engine.launchPersistentContext(profile, { ...opts, headless: true, viewport: { width: 1280, height: 800 } });
  // A browser under a test tool is no installed app: the gate gets the answer yes.
  await ctx.addInitScript(() => {
    // The test types into the notes that it opens: no read mode.
    if (localStorage.getItem("chaoz-read-mode") === null) localStorage.setItem("chaoz-read-mode", "0");
    StorageManager.prototype.persist = async () => true;
    StorageManager.prototype.persisted = async () => true;
  });
  console.log(`\n=== ${name} ${ctx.browser()?.version() ?? ""} ===`);
  const row = (label, median, worst, budget, more = "") => {
    const ok = worst <= budget;
    if (!ok) broken.push(`${name}: ${label}`);
    console.log(`${label.padEnd(52)} median ${ms(median)} ms  gate ${ms(worst)} ms  budget ${ms(budget)} ms  ${ok ? "pass" : "FAIL"}${more}`);
  };
  try {
    const page = await ctx.newPage();
    await page.goto(`http://127.0.0.1:${port}/app/?test`);
    await page.waitForSelector("html[data-ready]", { state: "attached", timeout: 30000 });
    const small = await page.evaluate(() => chaoz.call("create", "# A small note\n\nText."));
    const id = await page.evaluate((t) => chaoz.call("create", t), big.text);
    await page.evaluate(() => chaoz.refresh());
    const words = big.text.split(/\s+/).length;
    console.log(`note of ${words} words, ${big.text.length} characters`);

    for (const hide of [false, true]) {
      if (hide) await page.keyboard.press("Alt+h");
      const tag = hide ? ", Markdown hidden" : "";
      for (const [label, at] of [["open the note at its start", 0], ["open the note in the middle", Math.floor(big.text.length / 2)]]) {
        const frames = [];
        let fine = true;
        for (let i = 0; i < 7; i++) {
          await page.evaluate((s) => chaoz.open(s), small);
          const t = await page.evaluate(([id, at]) => chaoz.open(id, at), [id, at]);
          // The frame has the styles, and the place is on the screen.
          const seen = await page.evaluate((at) => {
            const v = chaoz.view();
            const c = v.coordsAtPos(Math.min(at, v.state.doc.length));
            const box = v.scrollDOM.getBoundingClientRect();
            return { styled: v.contentDOM.querySelectorAll('[class^="cz-"]').length > 0, on: !!c && c.top >= box.top && c.bottom <= box.bottom };
          }, at);
          fine = fine && seen.styled && seen.on;
          if (i > 0) frames.push(t.frame);
        }
        row(label + tag, pct(frames, 0.5), Math.max(...frames), 50, fine ? "" : "  NOT styled or not on the screen");
        if (!fine) broken.push(`${name}: ${label}: not styled or not on the screen`);
      }
      // Keys in the paragraph of 2,000 words, each with a real key event.
      await page.evaluate(([id, at]) => chaoz.open(id, at), [id, big.longAt + 6000]);
      await page.evaluate(() => (window.keys = chaoz.measureKeys()));
      for (const [label, key, n] of [["a key in a paragraph of 2,000 words", "x", 200], ["Down to the next line", "ArrowDown", 100]]) {
        for (let i = 0; i < n; i++) {
          const done = page.evaluate(() => Promise.race([keys.next(), new Promise((_, no) => setTimeout(() => no(new Error("the key made no update")), 5000))]));
          await page.keyboard.press(key);
          await done;
        }
        const s = await page.evaluate(() => keys.take());
        const work = s.map((x) => x.work);
        row(label + tag, pct(work, 0.5), pct(work, 0.99), 16, `  to the frame ${ms(pct(s.map((x) => x.frame), 0.5))} ms`);
      }
      const t0 = Date.now();
      await page.evaluate(() => chaoz.idle());
      const same = await page.evaluate(async (id) => (await chaoz.call("text", id)) === chaoz.text(), id);
      console.log(`${"the 200 keys are in the store".padEnd(52)} ${same}, ${Date.now() - t0} ms after the last key`);
      if (!same) broken.push(`${name}: the store does not have the text of the editor`);
      // The same text for the next round.
      await page.evaluate(([id, t]) => chaoz.call("setText", id, t), [id, big.text]);
      if (hide) {
        // Down keeps the x of the cursor, also when the new line shows its hidden characters
        // (ADR-014). A row that ends before the x cannot keep it.
        await page.evaluate(([id, at]) => chaoz.open(id, at), [id, big.longAt - 4000]);
        await page.evaluate(() => (window.keys = chaoz.measureKeys()));
        const place = () =>
          page.evaluate(() => {
            const v = chaoz.view();
            const sel = v.state.selection.main;
            return { x: v.coordsAtPos(sel.head, sel.assoc < 0 ? -1 : 1)?.left, rowEnd: v.moveToLineBoundary(sel, true, true).head === sel.head };
          });
        // Start inside a row, not at its end, with any font: the start of the row, then 3 letters.
        await page.keyboard.press("Home");
        for (let i = 0; i < 3; i++) await page.keyboard.press("ArrowRight");
        const x0 = (await place()).x;
        let drift = 0;
        let rows = 0;
        for (let i = 0; i < 60; i++) {
          const done = page.evaluate(() => keys.next());
          await page.keyboard.press("ArrowDown");
          await done;
          const p = await place();
          if (!p.rowEnd) {
            drift = Math.max(drift, Math.abs(p.x - x0));
            rows++;
          }
        }
        const ok = drift <= 12 && rows >= 30;
        console.log(`${"Down keeps the x of the cursor, Markdown hidden".padEnd(52)} ${drift.toFixed(1)} px at most over ${rows} rows  ${ok ? "pass" : "FAIL"}`);
        if (!ok) broken.push(`${name}: Down moved the x of the cursor by ${drift.toFixed(1)} px`);
      }
    }
    // The list with many notes (F055): it draws only the rows near the screen.
    await page.keyboard.press("Alt+h");
    const made = await page.evaluate(async () => {
      const t0 = performance.now();
      for (let i = 0; i < 3000; i++) await chaoz.call("create", `# Note ${i}\n\nThe text of the note with the number ${i} and the word marker${i % 50}.`);
      await chaoz.refresh();
      return performance.now() - t0;
    });
    const list = await page.evaluate(async () => {
      const ul = document.querySelector(".list ul");
      const drawn = document.querySelectorAll(".list li").length;
      ul.scrollTop = ul.scrollHeight;
      for (let i = 0; i < 100 && document.querySelector(".list li:last-child strong")?.textContent !== "A small note"; i++) await new Promise((r) => setTimeout(r, 20));
      const last = document.querySelector(".list li:last-child strong")?.textContent;
      const atEnd = document.querySelectorAll(".list li").length;
      ul.scrollTop = 0;
      const t = [];
      for (let i = 0; i < 30; i++) {
        const s = performance.now();
        await chaoz.refresh();
        t.push(performance.now() - s);
      }
      t.sort((a, b) => a - b);
      return { count: chaoz.count(), drawn, atEnd, last, refresh: [t[15], t[29]] };
    });
    const fine = list.count === 3002 && list.drawn <= 40 && list.atEnd <= 40 && list.last === "A small note";
    console.log(`${"a list of 3,002 notes".padEnd(52)} ${list.drawn} rows drawn at the start and ${list.atEnd} at the end, the last note shows: ${list.last === "A small note"}  ${fine ? "pass" : "FAIL"}  (3,000 notes made in ${(made / 1000).toFixed(1)} s)`);
    if (!fine) broken.push(`${name}: the list of 3,002 notes: ${JSON.stringify(list)}`);
    row("load the list of 3,002 notes again", list.refresh[0], list.refresh[1], 50);
    // The search after each key of a word, a number, and two words.
    const search = await page.evaluate(async () => {
      const t = [];
      let hits = 0;
      for (const text of ["marker7", "number 2999", "text note word"]) {
        for (let k = 1; k <= text.length; k++) {
          const s = performance.now();
          hits = (await chaoz.call("search", text.slice(0, k))).length;
          t.push(performance.now() - s);
        }
      }
      t.sort((a, b) => a - b);
      return { median: t[Math.floor(t.length / 2)], p99: t[Math.round((t.length - 1) * 0.99)], hits };
    });
    row("search after a key, 3,002 notes", search.median, search.p99, 50, `  ${search.hits} notes for the last text`);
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
