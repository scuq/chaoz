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
    // The test server has no icon for the root of the site.
    page.on("console", (m) => m.type() === "error" && !m.location().url.endsWith("/favicon.ico") && problems.push(`console: ${m.text()}`));
  };
  // A file that the policy refuses.
  await ctx.addInitScript(() => addEventListener("securitypolicyviolation", (e) => console.error(`policy: ${e.violatedDirective} ${e.blockedURI}`)));
  // The start gate (ADR-036): a browser that a test controls is no installed app, and most give
  // it no persistent storage. The answer of the browser comes from this switch in the tests.
  // "real" keeps the answer of the browser.
  await ctx.addInitScript(() => {
    // On the prototype: WebKit can give a new object for navigator.storage, and a change of
    // one object would be lost.
    const proto = StorageManager.prototype;
    const real = { persist: proto.persist, persisted: proto.persisted };
    const answer = (name) =>
      async function () {
        const mode = localStorage.getItem("test-persist") ?? "yes";
        return mode === "real" ? real[name].call(this) : mode === "yes";
      };
    proto.persist = answer("persist");
    proto.persisted = answer("persisted");
    // An installed app (ADR-036): the tests say so with a second switch.
    Object.defineProperty(Navigator.prototype, "standalone", { configurable: true, get: () => localStorage.getItem("test-installed") === "yes" });
  });
  const ready = async (page) => JSON.parse(await (await page.waitForSelector("html[data-ready]", { state: "attached", timeout: 30000 })).getAttribute("data-ready"));
  const titles = (page) => page.locator(".list li strong").allTextContents();
  const step = (text) => console.log(`  ok  ${text}`);
  console.log(`\n=== ${name} ${ctx.browser()?.version() ?? ""} ===`);
  try {
    const page = await ctx.newPage();
    watch(page);

    // The gate first, while the profile has no store.
    // A file of the origin that starts no client, to set the switch.
    await page.goto(app + "icon.svg");
    await page.evaluate(() => localStorage.setItem("test-persist", "real"));
    // A browser that asks the user gives no answer here: nobody answers the question.
    const real = await page.evaluate(async () => [await navigator.storage.persisted(), await Promise.race([navigator.storage.persist(), new Promise((ok) => setTimeout(() => ok("no answer, the browser asks the user"), 3000))])]);
    console.log(`  --  the answer of this browser to a page in a tab, with a test tool: persisted ${real[0]}, persist() ${real[1]}`);
    await page.evaluate(() => localStorage.setItem("test-persist", "no"));
    await page.goto(app);
    await page.waitForSelector("main.gate");
    assert.equal(await page.locator("main.gate h1").textContent(), "chaoz needs storage that stays");
    assert.ok((await page.locator("main.gate li").count()) >= 1);
    const used = await page.evaluate(async () => {
      const names = [];
      for await (const n of (await navigator.storage.getDirectory()).keys()) names.push(n);
      return {
        files: names,
        workers: (await navigator.serviceWorker.getRegistrations()).length,
        caches: (await caches.keys()).length,
        core: performance.getEntriesByType("resource").filter((r) => /\.wasm|worker-/.test(r.name)).length,
      };
    });
    assert.deepEqual(used, { files: [], workers: 0, caches: 0, core: 0 });
    step(`with no persistent storage the client shows the gate (${await page.locator("main.gate h2").textContent()}), opens no store, loads no core, and keeps no files`);
    await page.locator("main.gate button").click();
    await page.waitForSelector('main.gate[data-refusals="2"]');
    assert.equal(await page.locator("main.gate [role=status]").textContent(), "The browser still gives no storage that stays.");
    await page.evaluate(() => localStorage.setItem("test-persist", "yes"));
    await page.locator("main.gate button").click();
    await ready(page);
    step("Try again starts the client when the browser gives persistent storage");

    // An installed app starts with no persistent storage: Safari gives none (F049).
    await page.evaluate(() => (localStorage.setItem("test-persist", "no"), localStorage.setItem("test-installed", "yes")));
    await page.goto(app);
    await ready(page);
    await page.evaluate(() => localStorage.removeItem("test-installed"));
    await page.goto(app);
    await page.waitForSelector("main.gate");
    await page.evaluate(() => localStorage.setItem("test-persist", "yes"));
    step("an installed app starts with no persistent storage, and the same page in a tab does not");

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
    // The list shows each change at once, and the first note stays selected while notes come.
    assert.equal(await page.locator(".list li.selected strong").textContent(), "Reading list");
    assert.equal(await page.locator(".note .body").textContent(), notes[0]);
    step("the list shows the notes with title and preview, the newest first, and the text of the selected note");

    await page.locator(".list li", { hasText: "Groceries" }).click();
    // The text comes from the worker, after the click.
    await page.waitForFunction((t) => document.querySelector(".note .body")?.textContent === t, notes[1]);
    await page.locator(".list ul").focus();
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction((t) => document.querySelector(".note .body")?.textContent === t, notes[0]);
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("ArrowUp");
    await page.waitForFunction((t) => document.querySelector(".note .body")?.textContent === t, notes[2]);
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

    // Three tabs on one store (F050): one tab owns the store, the others use it through that tab.
    const role = (p, r) => p.waitForSelector(`html[data-role="${r}"]`, { state: "attached", timeout: 15000 });
    const open = async () => {
      const p = await ctx.newPage();
      watch(p);
      await p.goto(app + "?test");
      await ready(p);
      return p;
    };
    // The median and the p99 of 200 calls that read the list.
    const calls = (p) =>
      p.evaluate(async () => {
        const t = [];
        for (let i = 0; i < 200; i++) {
          const s = performance.now();
          await chaoz.call("notes", { limit: 50 });
          t.push(performance.now() - s);
        }
        t.sort((x, y) => x - y);
        return [t[100], t[198]];
      });
    const second = await open();
    const third = await open();
    await role(page, "owner");
    await role(second, "other");
    await role(third, "other");
    assert.deepEqual(await titles(second), ["Trip to Lisbon", "Groceries", "Reading list"]);
    const direct = await calls(page);
    const through = await calls(second);
    step(`a second and a third tab show the notes through the first tab: a call takes ${direct[0].toFixed(2)} ms (p99 ${direct[1].toFixed(2)}) in the tab with the store and ${through[0].toFixed(2)} ms (p99 ${through[1].toFixed(2)}) in an other tab`);

    await second.evaluate(() => chaoz.call("create", "# From the second tab"));
    for (const p of [page, second, third]) await p.waitForFunction(() => chaoz.rows()[0] === "From the second tab");
    step("a change in one tab shows in each tab");

    // The tab with the store hides: a visible tab takes the store.
    let t = Date.now();
    await page.evaluate(() => {
      Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await role(second, "owner");
    const hidden = Date.now() - t;
    await role(page, "other");
    await page.evaluate(() => {
      delete document.hidden;
      document.dispatchEvent(new Event("visibilitychange"));
    });
    assert.equal((await page.evaluate(() => chaoz.call("notes", { limit: 50 }))).length, 4);
    step(`the tab with the store hides, and a visible tab has the store after ${hidden} ms`);

    // The tab with the store closes while the other tabs read and write.
    const reads = Promise.all([page, third].map((p) => p.evaluate(() => Promise.all(Array.from({ length: 200 }, () => chaoz.call("notes", { limit: 50 }).then((r) => r.length))))));
    t = Date.now();
    await second.close();
    assert.ok((await reads).flat().every((n) => n === 4));
    const closed = Date.now() - t;
    await third.evaluate(() => chaoz.call("create", "# After the change of the owner"));
    for (const p of [page, third]) await p.waitForFunction(() => chaoz.rows()[0] === "After the change of the owner");
    assert.deepEqual(await page.evaluate(() => chaoz.rows()), await third.evaluate(() => chaoz.rows()));
    assert.equal((await page.evaluate(() => chaoz.rows())).length, 5);
    step(`the tab with the store closes during 400 calls of the other tabs: no call is lost, they end after ${closed} ms, and both tabs show the same 5 notes`);
    await third.close();
    await role(page, "owner");
    for (const title of ["From the second tab", "After the change of the owner"]) assert.ok((await titles(page)).includes(title));
    step("the last tab has the store again");

    // Attachments (F051): a file on OPFS for each, and each tab shows the images of a note.
    const png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    const other = await open();
    const made = await other.evaluate(async (b64) => {
      const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
      const a = await chaoz.call("attach", bytes);
      const again = await chaoz.call("attach", bytes);
      const id = await chaoz.call("create", `# A note with an image\n\nThe picture: ![dot.png](att:${a.hash}) and text after it.`);
      return { a, again, id, known: await chaoz.call("attachment", a.hash), none: await chaoz.call("attachment", "0".repeat(64)) };
    }, png);
    assert.match(made.a.hash, /^[0-9a-f]{64}$/);
    assert.deepEqual([made.a.size, made.a.mime], [70, "image/png"]);
    assert.deepEqual(made.again, made.a);
    assert.deepEqual(made.known, made.a);
    assert.equal(made.none, undefined);
    for (const p of [page, other]) {
      await p.waitForFunction(() => chaoz.rows()[0] === "A note with an image");
      const thumb = p.locator(".list li", { hasText: "A note with an image" }).locator(".images img");
      await thumb.waitFor();
      assert.equal(await thumb.evaluate((i) => i.decode().then(() => `${i.naturalWidth}x${i.naturalHeight}`)), "1x1");
      await p.locator(".list li", { hasText: "A note with an image" }).click();
      const image = p.locator(".note .images img");
      await image.waitFor();
      assert.equal(await image.evaluate((i) => i.decode().then(() => i.naturalWidth)), 1);
    }
    assert.equal(await page.locator(".list li", { hasText: "A note with an image" }).locator("p").textContent(), "The picture:  and text after it.");
    const stored = await page.evaluate(async () => {
      const names = [];
      for await (const n of (await (await navigator.storage.getDirectory()).getDirectoryHandle(".chaoz-files")).keys()) names.push(n);
      return names;
    });
    assert.deepEqual(stored, [made.a.hash]);
    await other.close();
    // Back to the list, for the narrow screen of the next step.
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    step("an attachment is one file with its hash as the name, the same bytes give the same attachment, and both tabs show the image in the list and in the note");

    await page.setViewportSize({ width: 390, height: 800 });
    assert.ok(await page.locator(".list").isVisible());
    assert.ok(!(await page.locator(".sidebar").isVisible()) && !(await page.locator(".note").isVisible()));
    await page.locator(".list li", { hasText: "Groceries" }).click();
    await page.waitForSelector(".note .body", { state: "visible" });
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
    const all = ["A note with an image", "After the change of the owner", "From the second tab", "Trip to Lisbon", "Groceries", "Reading list"];
    assert.deepEqual(await titles(page), all);
    step(`the notes are there after a reload, page ready after ${again.page_ms.toFixed(0)} ms`);

    // With no server: the service worker has each file of the client.
    await page.evaluate(() => navigator.serviceWorker.ready.then(() => new Promise((ok) => (navigator.serviceWorker.controller ? ok() : navigator.serviceWorker.addEventListener("controllerchange", ok)))));
    const files = await page.evaluate(async () => (await (await caches.open((await caches.keys())[0])).keys()).length);
    await new Promise((ok) => server.close(ok));
    server.closeAllConnections?.();
    server = null;
    await page.reload();
    const offline = await ready(page);
    assert.deepEqual(await titles(page), all);
    // The image comes from the file on OPFS, with no network.
    const kept = page.locator(".list li", { hasText: "A note with an image" }).locator(".images img");
    await kept.waitFor();
    assert.equal(await kept.evaluate((i) => i.decode().then(() => i.naturalWidth)), 1);
    assert.deepEqual(await page.evaluate((h) => chaoz.call("attachment", h), made.a.hash), made.a);
    step(`with no server the client starts from the ${files} files of the service worker, page ready after ${offline.page_ms.toFixed(0)} ms, and shows the image`);

    assert.deepEqual(problems, []);
    step("no error and no file that the content security policy refuses");
  } catch (e) {
    failed++;
    console.log(`  FAILED  ${e.message.split("\n").slice(0, 6).join("\n          ")}`);
    for (const p of problems) console.log(`          ${p}`);
    // What the page shows, to find the step that failed.
    for (const p of ctx.pages()) console.log(`          page: ${JSON.stringify(await p.evaluate(() => document.body?.innerText.slice(0, 200)).catch(() => ""))}`);
  } finally {
    await ctx.close();
    server?.close();
    server?.closeAllConnections?.();
    fs.rmSync(profile, { recursive: true, force: true });
  }
}
console.log(failed ? `\n${failed} browser(s) failed.` : "\nAll browsers pass.");
process.exit(failed ? 1 : 0);
