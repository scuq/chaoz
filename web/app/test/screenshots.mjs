// The pictures of the web client for the README: the example notes of
// docs/screenshots/examples.json in a new store of Chrome, a text note and an outline, in the
// light and the dark theme, at two pixels for each point. Needs the build of web/app/build.sh.
//
//   node test/screenshots.mjs DIR
import { chromium } from "playwright";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { start } from "./serve.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const out = process.argv[2];
if (!out) {
  console.error("usage: node test/screenshots.mjs DIR");
  process.exit(2);
}
fs.mkdirSync(out, { recursive: true });
const { notes } = JSON.parse(fs.readFileSync(path.join(here, "../../../docs/screenshots/examples.json"), "utf8"));

const { server, port } = await start();
const app = `http://127.0.0.1:${port}/app/`;
const browser = await chromium.launch({ channel: "chrome" });
try {
  const ctx = await browser.newContext({ viewport: { width: 1100, height: 760 }, deviceScaleFactor: 2 });
  // The browser gives storage that stays, as in test/e2e.mjs: the client starts in a tab.
  await ctx.addInitScript(() => {
    // The pictures show the edit mode, with the format bar.
    if (localStorage.getItem("chaoz-read-mode") === null) localStorage.setItem("chaoz-read-mode", "0");
    const yes = async () => true;
    StorageManager.prototype.persist = yes;
    StorageManager.prototype.persisted = yes;
  });
  const page = await ctx.newPage();
  await page.goto(app + "?test");
  await page.waitForSelector("html[data-ready]", { state: "attached", timeout: 30000 });
  // The notes, the oldest first, and the items of each outline in one batch.
  const ids = await page.evaluate(async (notes) => {
    const ids = [];
    for (const n of notes) {
      const id = await chaoz.call("create", n.text);
      const steps = [];
      const add = (items, at) => {
        for (const [text, state, children] of items) {
          steps.push(["create", "last", at, text, state]);
          add(children, `$${steps.length - 1}`);
        }
      };
      add(n.items ?? [], id);
      if (steps.length) await chaoz.call("outlineEdit", steps);
      ids.push(id);
    }
    await chaoz.refresh();
    return ids;
  }, notes);
  const text = ids[ids.length - 1];
  const outline = ids[notes.findIndex((n) => n.items?.length)];
  for (const scheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: scheme });
    await page.evaluate((id) => chaoz.select(id), text);
    await page.waitForFunction(() => !chaoz.outline() && chaoz.text().length > 0);
    await page.evaluate(() => chaoz.idle());
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(out, `web-main-${scheme}.png`) });
    await page.evaluate((id) => chaoz.select(id), outline);
    await page.waitForFunction(() => chaoz.outline()?.lines.length > 1);
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(out, `web-outline-${scheme}.png`) });
  }
  console.log(`pictures in ${out}`);
} finally {
  await browser.close();
  server.close();
}
