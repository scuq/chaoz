// The tests of the web client in real browsers (F048). Each browser gets a new profile.
// Usage: node test/e2e.mjs [--browsers chrome,firefox,webkit]
import { chromium, firefox, webkit } from "playwright";
import assert from "node:assert/strict";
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

const notes = [
  "# Reading list\n\nThe Pragmatic Programmer\nA Philosophy of Software Design\n\n#books",
  "# Groceries\n\n- [ ] Coffee beans\n- [x] Oat milk\n\n#home",
  "# Trip to Lisbon\n\nFlight on **Friday** at 07:40, hotel near the river.\n\n## To pack\n\n- [x] Passport\n- [ ] Charger and adapter\n\nSee also [[Reading list]]. #travel #2027",
];

let failed = 0;
for (const name of names) {
  const [engine, opts] = engines[name];
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), `chaoz-web-${name}-`));
  let { server, port } = await start();
  const app = `http://127.0.0.1:${port}/app/`;
  const ctx = await engine.launchPersistentContext(profile, { ...opts, headless: true, viewport: { width: 1280, height: 800 } });
  const problems = [];
  const watch = (page) => {
    page.on("pageerror", (e) => problems.push(`error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && problems.push(`console: ${m.text()}`));
  };
  // A file that the policy refuses.
  await ctx.addInitScript(() => addEventListener("securitypolicyviolation", (e) => console.error(`policy: ${e.violatedDirective} ${e.blockedURI}`)));
  const ready = async (page) => JSON.parse(await (await page.waitForSelector("html[data-ready]", { state: "attached", timeout: 30000 })).getAttribute("data-ready"));
  const titles = (page) => page.locator(".list li strong").allTextContents();
  const step = (text) => console.log(`  ok  ${text}`);
  console.log(`\n=== ${name} ${ctx.browser()?.version() ?? ""} ===`);
  try {
    const page = await ctx.newPage();
    watch(page);
    await page.goto(app + "?test");
    const first = await ready(page);
    assert.equal(await page.locator(".list .none").textContent(), "No notes");
    assert.equal(await page.locator(".note .none").textContent(), "No note selected");
    step(`an empty store opens: core ${first.version}, page ready after ${first.page_ms.toFixed(0)} ms (module ${first.module_ms.toFixed(0)}, files ${first.files_ms.toFixed(0)}, store ${first.open_ms.toFixed(0)})`);

    for (const text of notes) {
      await page.evaluate((t) => chaoz.call("create", t), text);
      // The time of the change orders the list.
      await page.waitForTimeout(5);
    }
    await page.evaluate(() => chaoz.refresh());
    assert.deepEqual(await titles(page), ["Trip to Lisbon", "Groceries", "Reading list"]);
    assert.equal(await page.locator(".list li p").first().textContent(), "Flight on Friday at 07:40, hotel near the river. To pack Passport Charger and adapter See also Reading list. #travel #2027");
    assert.equal(await page.locator(".list li.selected strong").textContent(), "Trip to Lisbon");
    assert.equal(await page.locator(".note .text").textContent(), notes[2]);
    step("the list shows the notes with title and preview, the newest first, and the text of the first note");

    await page.locator(".list li", { hasText: "Groceries" }).click();
    // The text comes from the worker, after the click.
    await page.waitForFunction((t) => document.querySelector(".note .text")?.textContent === t, notes[1]);
    await page.locator(".list ul").focus();
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction((t) => document.querySelector(".note .text")?.textContent === t, notes[0]);
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("ArrowUp");
    await page.waitForFunction((t) => document.querySelector(".note .text")?.textContent === t, notes[2]);
    step("a click and the keys Up and Down select a note");

    assert.deepEqual(await page.locator(".sidebar ul").nth(1).locator("button").allTextContents().then((t) => t.map((x) => x.replace("#", "").trim())), ["2027", "books", "home", "travel"]);
    await page.locator(".sidebar button", { hasText: "travel" }).click();
    await page.waitForFunction(() => document.querySelectorAll(".list li").length === 1);
    assert.deepEqual(await titles(page), ["Trip to Lisbon"]);
    await page.locator(".sidebar button", { hasText: "Todo" }).click();
    await page.waitForFunction(() => document.querySelectorAll(".list li").length === 2);
    assert.deepEqual(await titles(page), ["Trip to Lisbon", "Groceries"]);
    await page.locator(".sidebar button", { hasText: "Trash" }).click();
    await page.waitForSelector(".list .none");
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    await page.waitForFunction(() => document.querySelectorAll(".list li").length === 3);
    step("the views of the sidebar and the tags filter the list");

    const font = await page.evaluate(() => document.fonts.ready.then(() => [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family.replaceAll('"', ""))));
    assert.ok(font.includes("IBM Plex Sans"), `fonts: ${font}`);
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), "rgb(250, 249, 246)");
    await page.emulateMedia({ colorScheme: "dark" });
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), "rgb(8, 8, 8)");
    step("the fonts of the app load, and the light and the dark theme have the colors of the app");

    // A second tab: one worker of the origin can hold the store (F050 solves this).
    const second = await ctx.newPage();
    await second.goto(app);
    await second.waitForSelector("main.message h1");
    assert.equal(await second.locator("main.message h1").textContent(), "chaoz is open in a different tab");
    await second.close();
    step("a second tab says that the notes are open in a different tab");

    await page.setViewportSize({ width: 390, height: 800 });
    assert.ok(await page.locator(".list").isVisible());
    assert.ok(!(await page.locator(".sidebar").isVisible()) && !(await page.locator(".note").isVisible()));
    await page.locator(".list li", { hasText: "Groceries" }).click();
    await page.waitForSelector(".note .text", { state: "visible" });
    assert.ok(!(await page.locator(".list").isVisible()));
    await page.locator(".note .back").click();
    await page.locator(".list .menu").click();
    assert.ok(await page.locator(".sidebar").isVisible());
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    assert.ok(await page.locator(".list").isVisible());
    await page.setViewportSize({ width: 1280, height: 800 });
    step("a narrow screen shows one part at a time");

    await page.reload();
    const again = await ready(page);
    assert.deepEqual(await titles(page), ["Trip to Lisbon", "Groceries", "Reading list"]);
    step(`the notes are there after a reload, page ready after ${again.page_ms.toFixed(0)} ms`);

    // With no server: the service worker has each file of the client.
    await page.evaluate(() => navigator.serviceWorker.ready.then(() => new Promise((ok) => (navigator.serviceWorker.controller ? ok() : navigator.serviceWorker.addEventListener("controllerchange", ok)))));
    const files = await page.evaluate(async () => (await (await caches.open((await caches.keys())[0])).keys()).length);
    await new Promise((ok) => server.close(ok));
    server.closeAllConnections?.();
    server = null;
    await page.reload();
    const offline = await ready(page);
    assert.deepEqual(await titles(page), ["Trip to Lisbon", "Groceries", "Reading list"]);
    step(`with no server the client starts from the ${files} files of the service worker, page ready after ${offline.page_ms.toFixed(0)} ms`);

    assert.deepEqual(problems, []);
    step("no error and no file that the content security policy refuses");
  } catch (e) {
    failed++;
    console.log(`  FAILED  ${e.message.split("\n").slice(0, 6).join("\n          ")}`);
    for (const p of problems) console.log(`          ${p}`);
  } finally {
    await ctx.close();
    server?.close();
    server?.closeAllConnections?.();
    fs.rmSync(profile, { recursive: true, force: true });
  }
}
console.log(failed ? `\n${failed} browser(s) failed.` : "\nAll browsers pass.");
process.exit(failed ? 1 : 0);
