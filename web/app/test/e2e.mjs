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
    // The steps type into the notes that they open: the read mode is off, except in its own step.
    if (localStorage.getItem("chaoz-read-mode") === null) localStorage.setItem("chaoz-read-mode", "0");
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
    assert.equal(await page.locator(".list li.selected strong").textContent(), "Trip to Lisbon");
    assert.equal(await page.evaluate(() => chaoz.text()), notes[2]);
    step("the list shows the notes with title and preview, the newest first, and the text of the selected note");

    await page.locator(".list li", { hasText: "Groceries" }).click();
    // The text comes from the worker, after the click.
    await page.waitForFunction((t) => chaoz.text() === t, notes[1]);
    await page.locator(".list ul").focus();
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction((t) => chaoz.text() === t, notes[0]);
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("ArrowUp");
    await page.waitForFunction((t) => chaoz.text() === t, notes[2]);
    step("a click and the keys Up and Down select a note");

    assert.deepEqual(await page.locator(".sidebar ul").nth(1).locator("button").allTextContents().then((t) => t.map((x) => x.replace("#", "").trim())), ["2027", "books", "home", "travel"]);
    await page.locator(".sidebar button", { hasText: "travel" }).click();
    await page.waitForFunction(() => document.querySelectorAll(".list li").length === 1);
    assert.deepEqual(await titles(page), ["Trip to Lisbon"]);
    await page.locator(".sidebar button", { hasText: /^\s*Todo\s*$/ }).click();
    await page.waitForFunction(() => document.querySelectorAll(".list li").length === 2);
    assert.deepEqual(await titles(page), ["Trip to Lisbon", "Groceries"]);
    // No note has a task with @ai (ADR-047).
    await page.locator(".sidebar button", { hasText: "AI Todo" }).click();
    await page.waitForSelector(".list .none");
    await page.locator(".sidebar button", { hasText: "Trash" }).click();
    await page.waitForSelector(".list .none");
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    await page.waitForFunction(() => document.querySelectorAll(".list li").length === 3);
    step("the views of the sidebar and the tags filter the list");

    const font = await page.evaluate(() => document.fonts.ready.then(() => [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family.replaceAll('"', ""))));
    assert.ok(font.includes("IBM Plex Sans"), `fonts: ${font}`);
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), "rgb(250, 249, 246)");
    await page.emulateMedia({ colorScheme: "dark" });
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).color), "rgb(212, 212, 212)");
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
      const image = p.locator(".note .cz-image img");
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

    // The search of the list and the palette (F055).
    const field = page.locator(".list input");
    await field.fill("hotel");
    await page.waitForFunction(() => chaoz.rows().length === 1 && chaoz.rows()[0] === "Trip to Lisbon");
    assert.ok((await page.locator(".list li p").textContent()).includes("hotel near the river"));
    await field.press("Enter");
    await page.waitForFunction(() => document.activeElement?.getAttribute("role") === "listbox");
    await page.locator(".list li").click();
    // The editor of the clicked note: it has the match selected.
    await page.waitForFunction(() => chaoz.view()?.state.selection.main.empty === false && chaoz.text().startsWith("# Trip to Lisbon"));
    // The note opens at the match, and the match is selected.
    assert.equal(await page.evaluate(() => chaoz.view().state.sliceDoc(chaoz.view().state.selection.main.from, chaoz.view().state.selection.main.to)), "hotel");
    await field.fill("pass");
    await page.waitForFunction(() => chaoz.rows().length === 1);
    await field.fill("lis");
    await page.waitForFunction(() => chaoz.rows().length === 2);
    assert.deepEqual((await page.evaluate(() => chaoz.rows())).sort(), ["Reading list", "Trip to Lisbon"]);
    await field.fill("zzzzqqq");
    await page.waitForSelector(".list .none");
    assert.equal(await page.locator(".list .none").textContent(), "No note has these words");
    await field.press("Escape");
    await page.waitForFunction(() => chaoz.rows().length === 6);
    assert.equal(await field.inputValue(), "");
    step("the search field finds notes by a word and by the start of a word, shows the text around the match, and opens a note at the match");

    await page.keyboard.press("ControlOrMeta+k");
    const palette = page.locator("dialog.palette");
    await palette.waitFor();
    // Each command of the client is in the palette, with its key if it has one (principle 5).
    const listed = await palette.locator("li").evaluateAll((items) => items.map((li) => [li.querySelector(".title")?.textContent, li.querySelector("kbd")?.textContent ?? null]));
    const commands = await page.evaluate(() => chaoz.commands());
    for (const c of commands) assert.ok(listed.some(([title, key]) => title === c.title && key === c.key), `the command ${c.title}`);
    assert.ok(commands.length >= 12 && commands.find((c) => c.title === "New note").key.endsWith("N"));
    await palette.locator("input").fill("show trash");
    assert.equal(await palette.locator("li.selected .title").textContent(), "Show Trash");
    await page.keyboard.press("Enter");
    await page.waitForSelector(".list .none");
    assert.equal(await palette.count(), 0);
    await page.keyboard.press("ControlOrMeta+k");
    await palette.locator("input").fill("coffee");
    // The answer of the search, not the newest notes that the palette showed before it.
    await page.waitForFunction(() => document.querySelectorAll("dialog.palette li").length === 1);
    await palette.locator("li", { hasText: "Groceries" }).waitFor();
    await page.keyboard.press("ArrowDown");
    while ((await palette.locator("li.selected .title").textContent()) !== "Groceries") await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => chaoz.text().startsWith("# Groceries"));
    assert.equal(await page.evaluate(() => chaoz.view().state.sliceDoc(chaoz.view().state.selection.main.from, chaoz.view().state.selection.main.to)), "Coffee");
    await page.keyboard.press("ControlOrMeta+k");
    await palette.waitFor();
    await page.keyboard.press("Escape");
    await page.waitForFunction(() => !document.querySelector("dialog.palette"));
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    await page.waitForFunction(() => chaoz.rows().length === 6);
    step(`the palette on Ctrl+K lists the ${commands.length} commands with their keys, runs a command, and opens a note at its match`);

    // The editor (F053): the styles of the app, typing that saves, a new note, hidden Markdown
    // characters, and images in the text.
    await page.locator(".list li", { hasText: "Trip to Lisbon" }).click();
    await page.waitForFunction((t) => chaoz.text() === t, notes[2]);
    const look = await page.evaluate(() => {
      const one = (sel) => document.querySelector(`.cm-content ${sel}`);
      const css = (sel, prop) => one(sel) && getComputedStyle(one(sel))[prop];
      // The color of the first character of the note: the "#" of the heading.
      const first = document.createTreeWalker(one(".cm-line"), NodeFilter.SHOW_TEXT).nextNode();
      return {
        heading: one(".cz-heading1")?.textContent,
        size: css(".cz-heading1", "fontSize"),
        strong: css(".cz-strong", "fontWeight"),
        mark: getComputedStyle(first.parentElement).color,
        done: css(".cz-doneText", "textDecorationLine"),
        tags: [...document.querySelectorAll(".cm-content .cz-tag")].map((e) => e.textContent),
        family: css(".cm-line", "fontFamily"),
        width: one(".cm-line").getBoundingClientRect().width,
      };
    });
    assert.deepEqual({ ...look, family: look.family.includes("Lexend"), width: look.width > 16 * 36 }, { heading: "# Trip to Lisbon", size: "30.4px", strong: "700", mark: "rgb(74, 74, 74)", done: "line-through", tags: ["#travel", "#2027"], family: true, width: true });
    step("the editor shows a note with the type scale, the fonts, and the colors of the app");

    await page.keyboard.press("Alt+n");
    await page.waitForFunction(() => chaoz.text() === "" && document.activeElement?.classList.contains("cm-content"));
    const typed = "# Fresh note\n\nBody with **bold** text.";
    await page.keyboard.type(typed);
    await page.evaluate(() => chaoz.idle());
    await page.waitForFunction(() => chaoz.rows()[0] === "Fresh note");
    const fresh = await page.evaluate(async () => {
      const id = (await chaoz.call("notes", { limit: 1 }))[0].id;
      return { id, stored: await chaoz.call("text", id), shown: chaoz.text() };
    });
    assert.deepEqual([fresh.stored, fresh.shown], [typed, typed]);
    step("Alt+N makes a note, each key saves, and the list shows the new title");

    // F085: Cmd+F or Ctrl+F opens the find panel of the editor, not the find of the browser.
    await page.keyboard.press("ControlOrMeta+f");
    const findField = page.locator(".cm-search input[main-field]");
    await findField.waitFor();
    await findField.pressSequentially("bold");
    await findField.press("Enter");
    assert.equal(await page.evaluate(() => { const s = chaoz.view().state; return s.sliceDoc(s.selection.main.from, s.selection.main.to); }), "bold");
    await findField.press("Escape");
    await page.locator(".cm-search").waitFor({ state: "detached" });
    step("Cmd+F or Ctrl+F finds a word in a text note");

    const lineTexts = () => page.evaluate(() => [...chaoz.view().contentDOM.querySelectorAll(".cm-line")].map((l) => l.textContent));
    await page.keyboard.press("Alt+h");
    await page.waitForFunction(() => chaoz.view().contentDOM.querySelector(".cm-line").textContent === "Fresh note");
    // The line of the cursor shows its characters, the other lines do not.
    assert.deepEqual(await lineTexts(), ["Fresh note", "", "Body with **bold** text."]);
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("ArrowUp");
    await page.waitForFunction(() => chaoz.view().contentDOM.querySelector(".cm-line").textContent === "# Fresh note");
    assert.deepEqual(await lineTexts(), ["# Fresh note", "", "Body with bold text."]);
    assert.equal(await page.evaluate(() => chaoz.text()), typed);
    await page.reload();
    await ready(page);
    assert.equal(await page.locator(".note .option[aria-pressed]").textContent().then((t) => t.trim()), "Markdown hidden");
    await page.keyboard.press("Alt+h");
    await page.waitForFunction(() => document.querySelector(".note .option[aria-pressed]")?.textContent.trim() === "Markdown shown");
    step("Alt+H hides the Markdown characters outside the line of the cursor, the text stays the same, and the option stays after a reload");

    // With hidden Markdown, a task is a box to click, and a code block is a box with its language (F067).
    // F070: the code has colors, ~~~ and indented code blocks are boxes, ***x*** is bold and
    // italic, and --- is a rule.
    const tasks = "Tasks\n\n- [ ] one\n- [x] two\n- three\n\n```js\nlet x = 1 // one\n```\n\n***both***\n\n---\n\n~~~py\ndef f(): return \"s\"\n~~~\n\n    indented code\n\nend";
    const taskId = await page.evaluate((t) => chaoz.call("create", t), tasks);
    await page.evaluate(() => chaoz.refresh());
    await page.evaluate((id) => chaoz.select(id), taskId);
    await page.waitForFunction((t) => chaoz.text() === t, tasks);
    await page.keyboard.press("Alt+h");
    await page.evaluate(() => chaoz.view().dispatch({ selection: { anchor: chaoz.view().state.doc.length } }));
    await page.waitForFunction(() => document.querySelectorAll(".cm-content .cz-taskbox input").length === 2);
    const boxes = await page.evaluate(() => ({
      checked: [...document.querySelectorAll(".cm-content .cz-taskbox input")].map((i) => i.checked),
      bullets: document.querySelectorAll(".cm-content .cz-bullet").length,
      langs: [...document.querySelectorAll(".cm-content .cz-fence-lang")].map((e) => e.textContent),
      keywords: [...document.querySelectorAll(".cm-content .cz-tok-keyword")].map((e) => e.textContent),
      comments: [...document.querySelectorAll(".cm-content .cz-tok-comment")].map((e) => e.textContent),
      strings: [...document.querySelectorAll(".cm-content .cz-tok-string")].map((e) => e.textContent),
      both: [...document.querySelectorAll(".cm-content .cz-emphasis")].filter((e) => e.closest(".cz-strong") || e.querySelector(".cz-strong")).map((e) => e.textContent),
      rules: document.querySelectorAll(".cm-content .cm-line.cz-line-rule").length,
      indented: [...document.querySelectorAll(".cm-content .cm-line.cz-line-codeBlock")].some((l) => l.textContent === "    indented code"),
    }));
    assert.deepEqual(boxes, {
      checked: [false, true],
      bullets: 1,
      langs: ["js", "py"],
      keywords: ["let", "def", "return"],
      comments: ["// one"],
      strings: ['"s"'],
      both: ["both"],
      rules: 1,
      indented: true,
    });
    await page.locator(".cm-content .cz-taskbox input").first().click();
    await page.waitForFunction(() => chaoz.text().includes("- [x] one"));
    await page.evaluate(() => chaoz.idle());
    assert.ok((await page.evaluate((id) => chaoz.call("text", id), taskId)).includes("- [x] one"));
    // A click in the gap between the box and the text toggles the task, and the line keeps its
    // hidden Markdown (F086).
    const gap = await page.evaluate(() => {
      const r = document.querySelector(".cm-content .cz-taskbox").getBoundingClientRect();
      return { x: r.right - 2, y: r.top + r.height / 2 };
    });
    await page.mouse.click(gap.x, gap.y);
    await page.waitForFunction(() => chaoz.text().includes("- [ ] one"));
    assert.equal(await page.evaluate(() => document.querySelectorAll(".cm-content .cz-taskbox input").length), 2);
    await page.keyboard.press("Alt+h");
    await page.waitForFunction(() => document.querySelector(".note .option[aria-pressed]")?.textContent.trim() === "Markdown shown");
    step("with hidden Markdown, a click near the box of a task toggles it and keeps the Markdown hidden; a click on the box of a task marks it done and saves it, a code block shows its language and the colors of its code, and ~~~ blocks, indented code, ***bold italic*** and rules show");

    // A pasted image becomes an attachment, and its address goes into the text.
    await page.evaluate((id) => chaoz.select(id), fresh.id);
    await page.waitForFunction((t) => chaoz.text() === t, typed);
    const way = await page.evaluate(async (b64) => {
      const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
      const data = new DataTransfer();
      data.items.add(new File([bytes], "dot.png", { type: "image/png" }));
      const v = chaoz.view();
      v.focus();
      v.dispatch({ selection: { anchor: v.state.doc.length } });
      const before = chaoz.text();
      const waitFor = async () => {
        for (let i = 0; i < 40 && chaoz.text() === before; i++) await new Promise((r) => setTimeout(r, 50));
        return chaoz.text() !== before;
      };
      try {
        v.contentDOM.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
        if (await waitFor()) return "paste";
      } catch {}
      // A browser that gives a test no clipboard data: the same file as a drop.
      const box = v.contentDOM.getBoundingClientRect();
      v.contentDOM.dispatchEvent(new DragEvent("drop", { dataTransfer: data, bubbles: true, cancelable: true, clientX: box.right - 30, clientY: box.bottom - 60 }));
      return (await waitFor()) ? "drop" : "none";
    }, png);
    assert.notEqual(way, "none");
    assert.ok((await page.evaluate(() => chaoz.text())).includes(`![dot.png](att:${made.a.hash})`));
    const inText = page.locator(".note .cz-image img");
    await inText.waitFor();
    assert.equal(await inText.evaluate((i) => i.decode().then(() => i.naturalWidth)), 1);
    await page.evaluate(() => chaoz.idle());
    assert.equal(await page.evaluate((id) => chaoz.call("text", id), fresh.id), await page.evaluate(() => chaoz.text()));
    step(`an image from a ${way} becomes an attachment, shows under its line, and its address is in the saved text`);

    // Two tabs edit: the text of one shows in the other, and no text is lost when the tab with
    // the store closes during typing.
    const writer = await open();
    await writer.evaluate((id) => chaoz.select(id), fresh.id);
    const end = (p) => p.evaluate(() => (chaoz.view().focus(), chaoz.view().dispatch({ selection: { anchor: chaoz.view().state.doc.length } })));
    await end(writer);
    await writer.keyboard.type(" From the other tab.");
    await writer.evaluate(() => chaoz.idle());
    await page.waitForFunction(() => chaoz.text().endsWith(" From the other tab."));
    await page.evaluate(() => {
      Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await role(writer, "owner");
    await page.evaluate(() => {
      delete document.hidden;
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await end(page);
    const sentence = " And this after the tab with the store closed.";
    const typing = (async () => {
      for (const ch of sentence) await page.keyboard.type(ch);
    })();
    await page.waitForFunction(() => chaoz.text().includes(" And this"));
    await writer.close();
    await typing;
    await page.evaluate(() => chaoz.idle());
    await role(page, "owner");
    const after = await page.evaluate(async (id) => ({ stored: await chaoz.call("text", id), shown: chaoz.text(), saved: document.querySelector(".note .unsaved") === null }), fresh.id);
    assert.ok(after.shown.endsWith(" From the other tab." + sentence), after.shown.slice(-80));
    assert.deepEqual([after.stored === after.shown, after.saved], [true, true]);
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    step("a second tab edits the same note, and typing during the change of the owner loses no text");

    // The commands of the editor (F056): the keys, Return in lists, and tables.
    await page.keyboard.press("Alt+n");
    await page.waitForFunction(() => chaoz.text() === "" && document.activeElement?.classList.contains("cm-content"));
    const doc = () => page.evaluate(() => chaoz.text());
    await page.keyboard.type("Shopping");
    await page.keyboard.press("Alt+1");
    await page.waitForFunction(() => chaoz.text() === "# Shopping");
    await page.keyboard.press("Enter");
    await page.keyboard.press("Enter");
    await page.keyboard.type("milk");
    await page.keyboard.press("Alt+t");
    await page.keyboard.press("End");
    await page.keyboard.press("Enter");
    await page.keyboard.type("bread");
    await page.keyboard.press("Enter");
    await page.keyboard.press("Enter");
    assert.equal(await doc(), "# Shopping\n\n- [ ] milk\n- [ ] bread\n");
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("ControlOrMeta+Enter");
    assert.equal(await doc(), "# Shopping\n\n- [ ] milk\n- [x] bread\n");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.type("1. first");
    await page.keyboard.press("Enter");
    await page.keyboard.type("second");
    await page.keyboard.down("Shift");
    for (let i = 0; i < 6; i++) await page.keyboard.press("ArrowLeft");
    await page.keyboard.up("Shift");
    await page.keyboard.press("ControlOrMeta+b");
    assert.equal(await doc(), "# Shopping\n\n- [ ] milk\n- [x] bread\n1. first\n2. **second**");
    // The same key again takes the marks away, and the selection stays on the word.
    await page.keyboard.press("ControlOrMeta+b");
    assert.ok((await doc()).endsWith("2. second"), JSON.stringify(await doc()));
    await page.keyboard.press("ControlOrMeta+i");
    assert.ok((await doc()).endsWith("2. *second*"), JSON.stringify(await doc()));
    await page.keyboard.press("ControlOrMeta+i");
    await page.keyboard.press("ControlOrMeta+b");
    assert.ok((await doc()).endsWith("2. **second**"), JSON.stringify(await doc()));
    await page.keyboard.press("End");
    await page.keyboard.press("Enter");
    await page.keyboard.press("Enter");
    await page.keyboard.press("Alt+g");
    await page.keyboard.type("Item");
    assert.ok((await doc()).endsWith("2. **second**\n| Item | Column |\n|---|---|\n|  |  |\n"), JSON.stringify(await doc()));
    // The table shows its text while the cursor is in it, and draws as a table after.
    assert.equal(await page.locator(".note table.cz-table").count(), 0);
    await page.keyboard.press("ControlOrMeta+Home");
    const drawn = page.locator(".note table.cz-table");
    await drawn.waitFor();
    assert.deepEqual(await drawn.locator("th").allTextContents(), ["Item", "Column"]);
    assert.equal(await drawn.locator("td").count(), 2);
    await drawn.click();
    await page.waitForFunction(() => !document.querySelector(".note table.cz-table"));
    await page.evaluate(() => chaoz.idle());
    const shopping = await page.evaluate(async () => (await chaoz.call("notes", { limit: 1 }))[0]);
    assert.equal(await page.evaluate((id) => chaoz.call("text", id), shopping.id), await doc());
    // Each command of the editor is in the palette with its key.
    const formats = (await page.evaluate(() => chaoz.commands())).filter((c) => ["Bold", "Italic", "Code", "Link", "Heading 1", "Task", "Done or open", "Bulleted list", "Quote", "Table"].includes(c.title));
    assert.equal(formats.length, 10);
    assert.ok(formats.every((c) => c.key));
    step("the keys of the editor commands make the text of the app: headings, tasks, done, lists, bold, italic, and a table that draws as a table outside the cursor");

    // A new note that stays empty: Alt+N uses it again, and it goes to the trash when the user
    // leaves it.
    const before = await page.evaluate(() => chaoz.count());
    await page.keyboard.press("Alt+n");
    await page.waitForFunction(() => chaoz.text() === "");
    await page.keyboard.press("Alt+n");
    await page.waitForFunction((n) => chaoz.count() === n + 1, before);
    await page.evaluate((id) => chaoz.select(id), shopping.id);
    await page.waitForFunction((n) => chaoz.count() === n, before);
    await page.locator(".sidebar button", { hasText: "Trash" }).click();
    await page.waitForFunction(() => chaoz.count() === 1);
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    await page.waitForFunction((n) => chaoz.count() === n, before);
    step("a new note that stays empty is used again for the next new note, and goes to the trash when the user leaves it");

    // Links (F096): with hidden Markdown a click on the text of a link opens it, the pencil
    // selects its address, a long address is short, a paste of an address makes a link, and the
    // format bar runs the commands.
    {
      const long = "https://www.amazon.de/-/en/YU-YUSING-Floating-Shelves-Gaming/dp/B0HDSFW8L5/ref=sr_1_7?crid=L7F66J3O7NS7";
      const text = `Links\n\nBuy [amazon](${long}) now\n\nBare ${long} here\n\nlast`;
      const id = await page.evaluate((t) => chaoz.call("create", t), text);
      await page.evaluate(() => chaoz.refresh());
      await page.evaluate((i) => chaoz.select(i), id);
      await page.waitForFunction((t) => chaoz.text() === t, text);
      await page.evaluate(() => {
        window.opened = [];
        window.open = (url) => window.opened.push(url);
      });
      await page.keyboard.press("Alt+h");
      await page.evaluate(() => chaoz.view().dispatch({ selection: { anchor: chaoz.view().state.doc.length } }));
      await page.waitForFunction(() => document.querySelector(".cm-content .cz-link-edit"));
      const shown = await page.evaluate(() => ({
        link: [...document.querySelectorAll(".cm-line")].find((l) => l.textContent.startsWith("Buy")).textContent,
        bare: document.querySelector(".cm-content .cz-url")?.textContent,
      }));
      assert.equal(shown.link, "Buy amazon✎ now");
      assert.equal(shown.bare, "amazon.de/-/en/YU-YUSING-Floating-Shelves…");
      await page.locator(".cm-content .cz-link", { hasText: "amazon" }).first().click();
      await page.locator(".cm-content .cz-url").first().click();
      assert.deepEqual(await page.evaluate(() => window.opened), [long, long]);
      assert.equal(await page.evaluate(() => chaoz.text()), text, "a click opens and changes nothing");
      await page.locator(".cm-content .cz-link-edit").first().click();
      const sel = await page.evaluate(() => {
        const s = chaoz.view().state.selection.main;
        return chaoz.view().state.sliceDoc(s.from, s.to);
      });
      assert.equal(sel, long, "the pencil selects the address");
      // A paste of an address at the end makes a link with a short text.
      const pasted = await page.evaluate((url) => {
        const v = chaoz.view();
        v.focus();
        v.dispatch({ selection: { anchor: v.state.doc.length } });
        const data = new DataTransfer();
        data.setData("text/plain", url);
        const event = new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true });
        // Firefox gives a paste event of a script no clipboard data: a real paste has it.
        if (event.clipboardData?.getData("text/plain") !== url) return null;
        v.contentDOM.dispatchEvent(event);
        return chaoz.text();
      }, "https://example.org/a/very/long/path/that/goes/on/and/on/for/ever?x=1");
      if (pasted !== null) assert.ok(pasted.endsWith("last[example.org/a/very/long/path/that/goes…](https://example.org/a/very/long/path/that/goes/on/and/on/for/ever?x=1)"), pasted);
      // The format bar: Bold on a selected word.
      assert.equal(await page.locator(".cz-formatbar").isVisible(), true);
      await page.evaluate(() => {
        const v = chaoz.view();
        const at = v.state.doc.toString().indexOf("Links");
        v.dispatch({ selection: { anchor: at, head: at + 5 } });
      });
      await page.locator(".cz-formatbar button[data-command=bold]").click();
      await page.waitForFunction(() => chaoz.text().startsWith("**Links**"));
      await page.locator(".cz-formatbar button[data-command=heading]").click();
      await page.locator(".cz-formatbar-levels button", { hasText: "Heading 2" }).click();
      await page.waitForFunction(() => chaoz.text().startsWith("## **Links**"));
      await page.keyboard.press("Alt+h");
      // The store has the last change before the note goes to the trash.
      await page.waitForFunction(async (i) => (await chaoz.call("text", i)) === chaoz.text(), id);
      await page.evaluate(async (i) => {
        await chaoz.call("trash", i);
        await chaoz.refresh();
      }, id);
      await page.waitForFunction(() => !chaoz.rows().includes("## **Links**") && !chaoz.rows().includes("Links"));
    }
    step("links: a click on a link opens it, the pencil selects the address, a long address is short, a paste of an address makes a short link, and the format bar makes bold and a heading");

    // A column breaks only between words (F081): "AUC*" and "0.80" stay on one line.
    {
      const wide = await page.evaluate(async () => {
        const id = await chaoz.call("create", "Rerankers\n\n| Variant | AUC* | Dropped while keeping all 14 | Speed |\n|---|---|---|---|\n| bge-reranker-v2-m3, inventory entry as query | 0.94 | 71 % | 1.9 pairs/s |\n| both bge variants combined | 0.96 | 82 % (88 % allowing 1 miss) | half of 1.9 pairs/s |\n");
        await chaoz.refresh();
        await chaoz.select(id, false);
        return id;
      });
      await page.locator(".note table.cz-table").waitFor();
      const lines = await page.evaluate(() =>
        [...document.querySelectorAll(".note table.cz-table tr")].map((tr) => {
          const r = document.createRange();
          r.selectNodeContents(tr.children[1]);
          return new Set([...r.getClientRects()].map((x) => Math.round(x.top))).size;
        }),
      );
      assert.deepEqual(lines, [1, 1, 1], "the second column breaks inside a word");
      await page.evaluate(async (id) => (await chaoz.call("trash", id), await chaoz.refresh()), wide);
    }
    step("a column of a table breaks only between words");

    // At the width of a phone a wide table scrolls in itself, not the note (F118).
    {
      const size = page.viewportSize();
      await page.setViewportSize({ width: 393, height: 852 });
      const id = await page.evaluate(async () => {
        const id = await chaoz.call("create", "Wide\n\n| a | b | c | d |\n|---|---|---|---|\n| inventoryentry1 | inventoryentry2 | inventoryentry3 | inventoryentry4 |\n");
        await chaoz.refresh();
        await chaoz.select(id, false);
        return id;
      });
      await page.locator(".note table.cz-table").waitFor();
      const over = await page.evaluate(() => {
        const s = document.querySelector(".note .cm-scroller");
        const t = document.querySelector(".note table.cz-table");
        return [s.scrollWidth - s.clientWidth, t.scrollWidth > t.clientWidth];
      });
      await page.evaluate(async (id) => (await chaoz.call("trash", id), await chaoz.refresh()), id);
      await page.setViewportSize(size);
      assert.deepEqual(over, [0, true], "a wide table makes the note wider than the screen");
    }
    step("at the width of a phone a wide table scrolls in itself, and the note is as wide as the screen");

    // The table of contents (F073): [[_TOC_]] outside the cursor draws the headings as links.
    const guide = await page.evaluate(async () => {
      const id = await chaoz.call("create", "Guide\n[[_TOC_]]\n\n## Alpha\n\ntext\n\n### Beta **b**\n\n```\n# not a heading\n```");
      await chaoz.refresh();
      await chaoz.select(id);
      return id;
    });
    const toc = page.locator(".note nav.cz-toc");
    await toc.waitFor();
    assert.deepEqual(await toc.locator(".cz-toc-link").allTextContents(), ["Alpha", "Beta b"]);
    await toc.locator(".cz-toc-link", { hasText: "Beta" }).click();
    const head = () => page.evaluate(() => chaoz.view().state.selection.main.head);
    assert.equal(await head(), (await doc()).indexOf("### Beta"));
    await toc.locator(".cz-toc-fold").click();
    await page.waitForFunction(() => !document.querySelector(".note .cz-toc-link"));
    assert.match(await toc.textContent(), /Contents \(2\)/);
    await toc.locator(".cz-toc-fold").click();
    await toc.locator(".cz-toc-link").first().waitFor();
    // A click next to the links shows the text of the line.
    await toc.locator(".cz-toc-head span").click();
    await page.waitForFunction(() => !document.querySelector(".note nav.cz-toc"));
    assert.equal(await page.evaluate((id) => chaoz.call("text", id), guide), await doc());
    assert.ok((await doc()).includes("[[_TOC_]]"));
    const withGuide = await page.evaluate(() => chaoz.count());
    await page.evaluate(async (id) => {
      await chaoz.call("trash", id);
      await chaoz.refresh();
    }, guide);
    await page.waitForFunction((n) => chaoz.count() === n - 1, withGuide);
    step("a [[_TOC_]] line draws the headings as links outside the cursor: a link moves the cursor to its heading, the list folds, and the text stays the same");

    // The tag line (F075): with hidden Markdown, the second line with only tags draws as badges.
    const tagged = await page.evaluate(async () => {
      const id = await chaoz.call("create", "Trip\nbody #inline");
      await chaoz.refresh();
      await chaoz.select(id);
      return id;
    });
    await page.keyboard.press("Alt+h");
    await page.waitForFunction(() => document.querySelector(".note .option[aria-pressed]")?.textContent.trim() !== "Markdown shown");
    const bar = page.locator(".note .cz-tagbar");
    await bar.locator(".cz-tagadd").click();
    await page.keyboard.type("home");
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => chaoz.text() === "Trip\n#home\nbody #inline");
    await bar.locator(".cz-tagadd").click();
    await page.keyboard.type("two words");
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => chaoz.text() === "Trip\n#home #two-words\nbody #inline");
    assert.deepEqual(await bar.locator(".cz-tagbadge").allTextContents(), ["#home×", "#two-words×"]);
    await bar.locator(".cz-tagbadge", { hasText: "home" }).locator(".cz-tagremove").click();
    await page.waitForFunction(() => chaoz.text() === "Trip\n#two-words\nbody #inline");
    await bar.locator(".cz-tagremove").click();
    await page.waitForFunction(() => chaoz.text() === "Trip\nbody #inline");
    await page.keyboard.press("ControlOrMeta+z");
    await page.waitForFunction(() => chaoz.text() === "Trip\n#two-words\nbody #inline");
    await page.evaluate(() => chaoz.idle());
    assert.equal(await page.evaluate((id) => chaoz.call("text", id), tagged), "Trip\n#two-words\nbody #inline");
    await page.keyboard.press("Alt+h");
    await page.waitForFunction(() => document.querySelector(".note .option[aria-pressed]")?.textContent.trim() === "Markdown shown");
    assert.equal(await bar.count(), 0, "with the Markdown shown, the tag line is text");
    const withTagged = await page.evaluate(() => chaoz.count());
    await page.evaluate(async (id) => {
      await chaoz.call("trash", id);
      await chaoz.refresh();
    }, tagged);
    await page.waitForFunction((n) => chaoz.count() === n - 1, withTagged);
    step("with hidden Markdown, the tag line under the title shows badges: + Tag adds a tag, × removes it with its line when it is the last, undo brings it back, and the store has each change");

    // The outline (F058): Alt+O makes a note an outline, and the keys of the app (ADR-020).
    const packing = await page.evaluate(async () => {
      const id = await chaoz.call("create", "Packing\n- shirts\n- socks\n  - wool");
      await chaoz.refresh();
      await chaoz.select(id);
      return id;
    });
    const outline = () => page.evaluate(() => chaoz.outline());
    const lines = async () => (await outline())?.lines;
    const settle = () => page.evaluate(() => new Promise((ok) => requestAnimationFrame(() => setTimeout(ok, 0))));
    const keys = async (...list) => {
      for (const k of list) {
        await page.keyboard.press(k);
        await settle();
      }
    };
    await page.keyboard.press("Alt+o");
    await page.waitForFunction(() => chaoz.outline()?.lines.length === 3);
    assert.deepEqual(await outline().then(({ title, lines, selected, editing, drawn, rows }) => ({ title, lines, selected, editing, drawn, rows })), { title: "Packing", lines: ["shirts", "socks", "  wool"], selected: ["shirts"], editing: null, drawn: 4, rows: 4 });
    assert.equal(await page.locator(".outline [role=treeitem]").count(), 4);
    assert.equal((await page.locator('.outline [aria-level="3"]').textContent()).trim(), "wool");
    // Return adds an item below and edits it, Return in it adds the next one, Escape ends.
    await keys("Enter");
    await page.keyboard.type("shoes");
    await keys("Enter");
    await page.keyboard.type("hat");
    await keys("Escape");
    assert.deepEqual(await outline().then((o) => [o.lines, o.selected, o.editing]), [["shirts", "shoes", "hat", "socks", "  wool"], ["hat"], null]);
    // Tab indents, Cmd+Shift+Up moves one step into the end of the item above, Space marks done.
    await keys("Tab");
    assert.deepEqual(await lines(), ["shirts", "shoes", "  hat", "socks", "  wool"]);
    await keys("ControlOrMeta+Shift+ArrowUp");
    assert.deepEqual(await lines(), ["shirts", "  hat", "shoes", "socks", "  wool"]);
    await keys("Space");
    assert.deepEqual(await lines(), ["shirts", "  [done] hat", "shoes", "socks", "  wool"]);
    assert.equal(await page.locator(".outline .orow.done").count(), 1);
    // Alt+Return splits the text in the edit, Backspace at the start merges it again.
    await keys("ArrowDown", "F2", "ArrowLeft", "ArrowLeft", "Alt+Enter");
    assert.deepEqual(await outline().then((o) => [o.lines, o.editing]), [["shirts", "  [done] hat", "sho", "es", "socks", "  wool"], "es"]);
    await keys("Backspace");
    assert.deepEqual(await outline().then((o) => [o.lines, o.editing]), [["shirts", "  [done] hat", "shoes", "socks", "  wool"], "shoes"]);
    // Up at the first line of the text goes into the row above; Shift+Tab outdents in the edit.
    await keys("ArrowUp");
    assert.equal((await outline()).editing, "hat");
    await keys("Shift+Tab", "Escape");
    assert.deepEqual(await outline().then((o) => [o.lines, o.selected]), [["shirts", "[done] hat", "shoes", "socks", "  wool"], ["hat"]]);
    // Return or Escape in an empty added item removes it. Delete moves the item to the trash.
    await keys("Shift+Enter", "Escape");
    assert.deepEqual(await outline().then((o) => [o.lines, o.selected]), [["shirts", "[done] hat", "shoes", "socks", "  wool"], ["hat"]]);
    await keys("Delete");
    assert.deepEqual(await outline().then((o) => [o.lines, o.selected]), [["shirts", "shoes", "socks", "  wool"], ["shoes"]]);
    // Left collapses a branch, Right expands it; a click on the triangle too.
    await keys("ArrowDown", "ArrowLeft");
    assert.equal((await outline()).rows, 4);
    await keys("ArrowRight");
    await page.locator(".outline .fold").click();
    assert.equal((await outline()).rows, 4);
    await page.locator(".outline .fold").click();
    // A double-click edits the item at the place of the click.
    await page.locator(".outline .orow", { hasText: "wool" }).dblclick();
    await page.waitForFunction(() => chaoz.outline().editing === "wool");
    await page.keyboard.press("End");
    await page.keyboard.type(" socks");
    await keys("Escape");
    // F085: Cmd+F or Ctrl+F finds in the items, also in a collapsed branch, and Escape edits the match.
    await page.locator(".outline .fold").click();
    assert.equal((await outline()).rows, 4);
    await page.keyboard.press("ControlOrMeta+f");
    const outlineFind = page.getByRole("searchbox", { name: "Find in the note" });
    await outlineFind.waitFor();
    await outlineFind.fill("SO");
    assert.equal(await page.locator(".findbar .count").textContent(), "1 of 2");
    assert.deepEqual((await outline()).selected, ["socks"]);
    await outlineFind.press("Enter");
    assert.equal(await page.locator(".findbar .count").textContent(), "2 of 2");
    assert.deepEqual(await outline().then((o) => [o.selected, o.rows]), [["wool socks"], 5]);
    assert.equal(await page.locator(".outline .orow.found").count(), 2);
    await outlineFind.press("Enter");
    assert.deepEqual((await outline()).selected, ["socks"]);
    await outlineFind.press("Shift+Enter");
    await outlineFind.press("Escape");
    await page.waitForFunction(() => chaoz.outline().editing === "wool socks");
    assert.equal(await page.evaluate(() => { const s = chaoz.view().state; return s.sliceDoc(s.selection.main.from, s.selection.main.to); }), "so");
    assert.equal(await page.locator(".findbar").count(), 0);
    await keys("Escape");
    step("Cmd+F or Ctrl+F in an outline finds the items, opens a collapsed branch, and Escape edits the match");
    // The title row: its text is the first line of the note.
    await keys("Home", "ArrowUp", "ArrowUp", "ArrowUp", "ArrowUp", "F2");
    assert.equal((await outline()).editing, "title");
    await page.keyboard.type(" list");
    await keys("Escape");
    await page.evaluate(() => chaoz.idle());
    const expected = ["shirts", "shoes", "socks", "  wool socks"];
    const storedOutline = async (p, id) =>
      p.evaluate(async (id) => {
        const rows = JSON.parse(await chaoz.call("outline", id));
        const kids = new Map();
        for (const r of rows.slice(1)) kids.set(r[1], [...(kids.get(r[1]) ?? []), r]);
        const out = [];
        const walk = (p, d) => (kids.get(p) ?? []).forEach((r) => (out.push(`${"  ".repeat(d)}${r[3] ? `[${r[3]}] ` : ""}${r[2]}`), walk(r[0], d + 1)));
        walk(id, 0);
        return { title: rows[0][2], lines: out };
      }, id);
    await page.waitForFunction(() => document.querySelector(".outline .orow.title")?.textContent.trim() === "Packing list");
    assert.deepEqual(await storedOutline(page, packing), { title: "Packing list", lines: expected });
    // The list shows the new title soon after the change.
    await page.waitForFunction(() => document.querySelector(".list li strong")?.textContent === "Packing list");
    step("an outline: Alt+O makes it, Return adds items, Tab and Shift+Tab, a move, done, split and merge, Up across rows, delete, collapse, a double-click edits, and the store has each change");

    // A second tab shows the outline and hears of its changes; the edit of the first tab stays.
    const outlineTab = await open();
    await outlineTab.evaluate((id) => chaoz.select(id), packing);
    await outlineTab.waitForFunction(() => chaoz.outline()?.lines.length === 4);
    await keys("ArrowDown", "F2");
    await outlineTab.keyboard.press("ArrowDown");
    await outlineTab.keyboard.press("Tab");
    await outlineTab.evaluate(() => chaoz.idle());
    await page.waitForFunction(() => chaoz.outline().lines[1] === "  shoes");
    assert.equal((await outline()).editing, "shirts");
    await page.keyboard.type("!");
    await keys("Escape");
    await page.evaluate(() => chaoz.idle());
    await outlineTab.waitForFunction(() => chaoz.outline().lines[0] === "shirts!");
    await outlineTab.close();
    // Alt+O makes the outline a text note again, with the items as a Markdown list.
    await keys("Alt+o");
    await page.waitForFunction(() => !chaoz.outline() && chaoz.text().includes("- shirts!"));
    assert.equal(await page.evaluate(() => chaoz.text()), "Packing list\n\n- shirts!\n  - shoes\n- socks\n  - wool socks\n");
    await keys("Alt+o");
    await page.waitForFunction(() => chaoz.outline()?.lines.length === 4);
    assert.deepEqual(await storedOutline(page, packing), { title: "Packing list", lines: ["shirts!", "  shoes", "socks", "  wool socks"] });
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    step("a second tab shows the changes of the outline, the edit of the first tab stays, and Alt+O makes the outline a text note and back");

    // The commands of the outline (F059): letters, selection, undo, focus, tasks, and depth.
    const week = await page.evaluate(async () => {
      const id = await chaoz.call("create", "Week");
      await chaoz.call("outlineEdit", [
        ["create", "last", id, "Monday", ""],
        ["create", "last", "$0", "gym", ""],
        ["create", "last", "$0", "shop", ""],
        ["create", "last", id, "Tuesday", ""],
        ["create", "last", "$3", "work", ""],
        ["create", "last", "$4", "call", ""],
        ["create", "last", id, "Wednesday", ""],
      ]);
      await chaoz.refresh();
      await chaoz.select(id);
      return id;
    });
    await page.waitForFunction(() => chaoz.outline()?.lines.length === 7);
    const outlineView = async () => {
      const o = await outline();
      return { lines: o.lines, selected: o.selected, shown: o.shown };
    };
    // Undo reads the outline again from the store, and a paste comes after the browser reads the
    // clipboard: the value, again for at most 2 s.
    const settled = async (read, expected) => {
      let got;
      for (const end = Date.now() + 2000; ; await page.waitForTimeout(25)) {
        got = await read();
        if (JSON.stringify(got) === JSON.stringify(expected) || Date.now() > end) break;
      }
      assert.deepEqual(got, expected);
    };
    // j and k select, g g and G go to the first and the last row.
    await keys("j", "j", "k");
    assert.deepEqual((await outline()).selected, ["gym"]);
    await keys("G");
    assert.deepEqual((await outline()).selected, ["Wednesday"]);
    await keys("g");
    assert.equal((await outline()).pending, "g");
    assert.equal((await page.locator(".outline-box .foot kbd").textContent()).trim(), "g");
    await keys("g");
    assert.deepEqual(await outline().then((o) => [o.selected, o.pending]), [["Week"], ""]);
    // > > indents, < < outdents, m j moves down, u undoes each.
    await keys("j", "j", "j", ">", ">");
    assert.deepEqual((await outline()).lines, ["Monday", "  gym", "    shop", "Tuesday", "  work", "    call", "Wednesday"]);
    await keys("u");
    await settled(() => outlineView().then((v) => [v.lines[2], v.selected]), ["  shop", ["shop"]]);
    await keys("m", "j");
    assert.deepEqual((await outline()).lines.slice(0, 4), ["Monday", "  gym", "Tuesday", "  shop"]);
    await keys("ControlOrMeta+z");
    await settled(async () => (await outline()).lines.slice(0, 4), ["Monday", "  gym", "  shop", "Tuesday"]);
    // Shift+Down selects more items, and Shift+Tab outdents them all, u moves them back; d d
    // moves them to the trash, and u brings them back.
    await keys("k", "Shift+ArrowDown", "Shift+Tab");
    assert.deepEqual(await outlineView().then((v) => [v.lines.slice(0, 4), v.selected]), [["Monday", "gym", "shop", "Tuesday"], ["gym", "shop"]]);
    await keys("u");
    await settled(() => outlineView().then((v) => [v.lines.slice(0, 4), v.selected]), [["Monday", "  gym", "  shop", "Tuesday"], ["gym", "shop"]]);
    await keys("d", "d");
    assert.deepEqual((await outline()).lines.slice(0, 2), ["Monday", "Tuesday"]);
    await keys("u");
    await settled(() => outlineView().then((v) => [v.lines.slice(0, 3), v.selected]), [["Monday", "  gym", "  shop"], ["gym", "shop"]]);
    // y p duplicates with the branch, t t makes a task, Space marks it done, z d hides it.
    await keys("g", "g", "j", "y", "p");
    assert.deepEqual((await outline()).lines.slice(0, 6), ["Monday", "  gym", "  shop", "Monday", "  gym", "  shop"]);
    await keys("u");
    await settled(async () => (await outline()).lines.length, 7);
    await keys("j", "t", "t");
    assert.equal((await outline()).lines[1], "  [open] gym");
    await keys("Space");
    assert.equal((await outline()).lines[1], "  [done] gym");
    await keys("z", "d");
    assert.deepEqual(await outline().then((o) => [o.hidesDone, o.shown.includes("gym"), o.selected]), [true, false, ["Monday"]]);
    assert.ok((await page.locator(".outline-box .foot").textContent()).includes("Done items hidden"));
    await keys("Alt+d");
    assert.deepEqual(await outline().then((o) => [o.hidesDone, o.shown.includes("gym")]), [false, true]);
    // 1 collapses to depth 1, 0 expands all; Left and Right collapse and expand one branch.
    await keys("1");
    assert.deepEqual((await outline()).shown, ["Week", "Monday", "Tuesday", "Wednesday"]);
    await keys("0");
    assert.equal((await outline()).rows, 8);
    // f f focuses on the branch, with the path over it; f u and Shift+Left go back.
    await keys("j", "j", "j", "j");
    assert.deepEqual((await outline()).selected, ["work"]);
    await keys("f", "f");
    assert.deepEqual(await outline().then((o) => [o.hoist, o.shown, o.selected]), ["work", ["work", "call"], ["call"]]);
    assert.deepEqual((await page.locator(".outline-box .path button").allTextContents()).map((t) => t.trim()), ["Week", "Tuesday"]);
    await keys("Shift+ArrowLeft");
    assert.deepEqual(await outline().then((o) => [o.hoist, o.shown, o.selected]), ["Tuesday", ["Tuesday", "work", "call"], ["work"]]);
    await keys("f", "u");
    assert.deepEqual(await outline().then((o) => [o.hoist, o.selected]), [null, ["Tuesday"]]);
    // A click on the path focuses on that item.
    await keys("j", "Shift+ArrowRight");
    assert.equal((await outline()).hoist, "work");
    await page.locator(".outline-box .path button", { hasText: "Week" }).click();
    assert.deepEqual(await outline().then((o) => [o.hoist, o.rows]), [null, 8]);
    // Cmd+A selects all rows; a drag across rows and Shift+click select adjacent items.
    await keys("ControlOrMeta+a");
    assert.equal((await outline()).selected.length, 8);
    const rowBox = async (text) => page.locator(".outline .orow", { hasText: new RegExp(`^\\s*${text}\\s*$`) }).boundingBox();
    const dragStart = await rowBox("Monday");
    const dragEnd = await rowBox("shop");
    await page.mouse.move(dragStart.x + 60, dragStart.y + dragStart.height / 2);
    await page.mouse.down();
    await page.mouse.move(dragEnd.x + 60, dragEnd.y + dragEnd.height / 2, { steps: 4 });
    await page.mouse.up();
    assert.deepEqual((await outline()).selected, ["Monday", "gym", "shop"]);
    await page.locator(".outline .orow", { hasText: "Wednesday" }).click({ modifiers: ["Shift"] });
    assert.equal((await outline()).selected.length, 7);
    // The palette has the commands of the outline with their keys.
    const outlineListed = (await page.evaluate(() => chaoz.commands())).filter((c) => ["Indent the items", "Undo the last outline command", "Focus on the branch", "Hide or show the done items", "Collapse all"].includes(c.title));
    assert.equal(outlineListed.length, 5);
    assert.ok(outlineListed.every((c) => c.key));
    // g o opens an item as a note.
    await keys("Escape", "G", "g", "o");
    await page.waitForFunction(() => !chaoz.outline() && chaoz.text() === "Wednesday");
    await page.evaluate((id) => chaoz.select(id), week);
    await page.waitForFunction(() => chaoz.outline()?.lines.length === 7);
    await page.evaluate(() => chaoz.idle());
    assert.deepEqual(await storedOutline(page, week), { title: "Week", lines: ["Monday", "  [done] gym", "  shop", "Tuesday", "  work", "    call", "Wednesday"] });
    // Copy and paste in the command mode (F060), with the real keys and the clipboard of the
    // browser: the selected items as a Markdown list, and the lines of the clipboard as items
    // with their hierarchy and tasks; u takes the paste back. A text clipField reads and fills the
    // clipboard.
    const clipField = async (text) => {
      await page.evaluate((text) => {
        document.getElementById("clip")?.remove();
        const t = document.createElement("textarea");
        t.id = "clip";
        t.value = text;
        document.body.append(t);
        t.focus();
        t.select();
      }, text);
    };
    const toOutline = () => page.evaluate(() => (document.getElementById("clip")?.remove(), document.querySelector(".outline").focus()));
    await keys("g", "g", "j", "Shift+ArrowDown", "Shift+ArrowDown", "ControlOrMeta+c");
    await clipField("");
    await keys("ControlOrMeta+v");
    await settled(() => page.evaluate(() => document.getElementById("clip").value), "- Monday\n  - gym\n  - shop");
    await clipField("- x\n\t- [ ] x1\n\t\t* x2\n  - [x] y1\n- z");
    await keys("ControlOrMeta+c");
    await toOutline();
    await keys("Escape", "G", "ControlOrMeta+v");
    await settled(() => outline().then((o) => [o.lines.slice(6), o.selected]), [["Wednesday", "x", "  [open] x1", "    x2", "  [done] y1", "z"], ["x", "z"]]);
    await keys("u");
    await settled(async () => (await outline()).lines.slice(6), ["Wednesday"]);
    // The palette exports the note with its outline as Markdown and as OPML.
    const exported = async (title) => {
      const got = page.waitForEvent("download");
      await page.keyboard.press("ControlOrMeta+k");
      await page.keyboard.type(title);
      await page.keyboard.press("Enter");
      const d = await got;
      return [d.suggestedFilename(), fs.readFileSync(await d.path(), "utf8")];
    };
    assert.deepEqual(await exported("Export the note as Markdown"), ["Week.md", "Week\n\n- Monday\n  - [x] gym\n  - shop\n- Tuesday\n  - work\n    - call\n- Wednesday\n"]);
    const [opmlName, opmlText] = await exported("Export the note as OPML");
    assert.equal(opmlName, "Week.opml");
    assert.ok(opmlText.includes('    <outline text="Week">\n      <outline text="Monday">\n        <outline text="gym" _status="checked"/>'), opmlText);
    step("in the outline Cmd+C copies the items as Markdown, Cmd+V pastes lines as items with their levels and tasks, and the palette exports Markdown and OPML");
    // Back up all notes (F079): one zip with each note as Markdown, the attachments, and the index.
    {
      const got = page.waitForEvent("download");
      await page.keyboard.press("ControlOrMeta+k");
      await page.keyboard.type("Back up all notes");
      await page.keyboard.press("Enter");
      const d = await got;
      const zip = fs.readFileSync(await d.path());
      assert.match(d.suggestedFilename(), /^chaoz-backup-\d{4}-\d{2}-\d{2}\.zip$/);
      assert.equal(zip.readUInt32LE(0), 0x04034b50);
      const text = zip.toString("latin1");
      assert.ok(text.includes("notes/week-") && text.includes("chaoz-backup.json") && /attachments\/[0-9a-f]{64}\.png/.test(text), "the backup lacks a note, the index, or an image");
      assert.ok(text.includes("Week\n\n- Monday\n  - [x] gym"), "the outline is not Markdown in the backup");
      await page.waitForFunction(() => /Backed up \d+ notes and [1-9]\d* attachments\./.test(document.querySelector(".notice")?.textContent ?? ""));
      await page.locator(".notice button").click();
    }
    step("the palette backs up all notes as one zip with the notes as Markdown, the attachments, and an index");

    // The menu of a note (F080): a right click opens it; pin, archive, trash, and put back. Search
    // does not find an archived note; the Archive view shows it.
    {
      const okapi = await page.evaluate(async () => {
        const id = await chaoz.call("create", "Okapi notes\nan okapi in the forest");
        await chaoz.refresh();
        return id;
      });
      const row = page.locator(`#note-${okapi}`);
      const menu = async (title) => {
        await row.click({ button: "right" });
        await page.locator(".context button", { hasText: title }).click();
        await page.waitForFunction(() => !document.querySelector(".context"));
      };
      await menu("Pin Note");
      await page.waitForFunction(() => chaoz.rows()[0] === "Okapi notes");
      await row.click({ button: "right" });
      assert.deepEqual(await page.locator(".context button").allTextContents(), ["Unpin Note", "Archive Note", "Export as Markdown", "Export as OPML", "Export as PDF", "Move Note to Trash"]);
      await page.keyboard.press("Escape");
      await page.waitForFunction(() => !document.querySelector(".context"));
      await menu("Archive Note");
      await page.waitForFunction(() => !chaoz.rows().includes("Okapi notes"));
      const search = page.locator(".list input[type=search]");
      await search.fill("okapi");
      await page.waitForFunction(() => document.querySelector(".list .none") && chaoz.count() === 0);
      await search.fill("");
      await page.locator(".sidebar button", { hasText: "Archive" }).click();
      await page.waitForFunction(() => chaoz.rows().includes("Okapi notes"));
      await menu("Move Out of the Archive");
      await page.waitForFunction(() => !chaoz.rows().includes("Okapi notes"));
      await page.locator(".sidebar button", { hasText: "All Notes" }).click();
      await page.waitForFunction(() => chaoz.rows().includes("Okapi notes"));
      await menu("Move Note to Trash");
      await page.waitForFunction(() => !chaoz.rows().includes("Okapi notes"));
      await page.locator(".sidebar button", { hasText: "Trash" }).click();
      await page.waitForFunction(() => chaoz.rows().includes("Okapi notes"));
      await menu("Put Back");
      await page.locator(".sidebar button", { hasText: "All Notes" }).click();
      await page.waitForFunction(() => chaoz.rows().includes("Okapi notes"));
      await page.evaluate(async (id) => {
        await chaoz.call("setPinned", id, false);
        await chaoz.call("trash", id);
        await chaoz.refresh();
      }, okapi);
      await page.waitForFunction(() => !chaoz.rows().includes("Okapi notes"));
    }
    step("a right click on a note opens its menu: pin, archive, trash, and put back; search does not find an archived note");

    // AI memory (F092): a note with the tag #ai-memory is not in All Notes, the tags or the
    // search; the view AI Memory shows it.
    {
      const memory = await page.evaluate(async () => {
        const id = await chaoz.call("create", "Memory of the agents\n#ai-memory #agentsonly\n\n- a quokka fact");
        await chaoz.refresh();
        return id;
      });
      await page.locator(".sidebar button", { hasText: "All Notes" }).click();
      await page.waitForFunction(() => chaoz.rows().length > 0);
      assert.ok(!(await page.evaluate(() => chaoz.rows())).includes("Memory of the agents"));
      const tags = await page.locator(".sidebar button").allTextContents();
      assert.ok(!tags.some((t) => /ai-memory|agentsonly/.test(t)), tags.join(", "));
      const search = page.locator(".list input[type=search]");
      await search.fill("quokka");
      await page.waitForFunction(() => document.querySelector(".list .none") && chaoz.count() === 0);
      await search.fill("");
      await page.locator(".sidebar button", { hasText: "AI Memory" }).click();
      await page.waitForFunction(() => chaoz.rows().includes("Memory of the agents"));
      await page.evaluate(async (id) => {
        await chaoz.call("trash", id);
        await chaoz.refresh();
      }, memory);
      await page.waitForFunction(() => !chaoz.rows().includes("Memory of the agents"));
      await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    }
    step("a note with the tag #ai-memory is only in the view AI Memory, not in the lists, the tags or the search");

    // Game data (F121): a note with the tag #nyx24 is not in All Notes, the tags or the search;
    // the view Game Builds shows it, and a search in Game Builds finds it.
    {
      const game = await page.evaluate(async () => {
        const id = await chaoz.call("create", "Sorc build\n#nyx24/d4 #gameonly\n\n- a wombat ring");
        await chaoz.refresh();
        return id;
      });
      await page.locator(".sidebar button", { hasText: "All Notes" }).click();
      await page.waitForFunction(() => chaoz.rows().length > 0);
      assert.ok(!(await page.evaluate(() => chaoz.rows())).includes("Sorc build"));
      const tags = await page.locator(".sidebar button").allTextContents();
      assert.ok(!tags.some((t) => /nyx24|gameonly/.test(t)), tags.join(", "));
      const search = page.locator(".list input[type=search]");
      await search.fill("wombat");
      await page.waitForFunction(() => document.querySelector(".list .none") && chaoz.count() === 0);
      await search.fill("");
      await page.locator(".sidebar button", { hasText: "Game Builds" }).click();
      await page.waitForFunction(() => chaoz.rows().includes("Sorc build"));
      await search.fill("wombat");
      await page.waitForFunction(() => chaoz.count() === 1 && chaoz.rows().includes("Sorc build"));
      await search.fill("");
      await page.evaluate(async (id) => {
        await chaoz.call("trash", id);
        await chaoz.refresh();
      }, game);
      await page.waitForFunction(() => !chaoz.rows().includes("Sorc build"));
      await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    }
    step("a note with the tag #nyx24 is only in the view Game Builds, not in the lists, the tags or the search; a search in Game Builds finds it");

    // Game Builds (F124): a profile opens in the view with its slots, skills and inbox; a ring
    // entered by hand moves the old one under History; compare shows the old values; the core
    // refuses a block that does not fit; Delete all parsed empties the parsed captures.
    {
      await page.locator(".sidebar button", { hasText: "Game Builds" }).click();
      const made = await page.evaluate(async () => {
        const block = (title, data) => `${title}\n\`\`\`nyx24\n${JSON.stringify(data)}\n\`\`\``;
        const png = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="), (c) => c.charCodeAt(0));
        const { hash } = await chaoz.call("attach", png);
        const capture = (n) => `Capture: item 00:0${n}\n![capture](att:${hash}) (expires 2099-01-01 00:00 UTC)\n\`\`\`nyx24-capture\n{"phash":"p${n}"}\n\`\`\``;
        const inbox = await chaoz.call("create", "nyx24 inbox\n#nyx24/inbox");
        await chaoz.call("outlineEdit", [["create", "last", inbox, capture(1), "done"], ["create", "last", inbox, capture(2), ""]]);
        const id = await chaoz.call("create", "Sorc: Lyra\n#nyx24/profile");
        await chaoz.call("outlineEdit", [
          ["create", "last", id, "Character", ""],
          ["create", "last", "$0", block("Lyra", { type: "character", name: "Lyra", class: "sorcerer", level: 60, world_tier: 4 }), ""],
          ["create", "last", id, "Build goal", ""],
          ["create", "last", id, "Equipped", ""],
          ["create", "last", "$3", block("Band of Ember", { type: "item", slot: "ring1", name: "Band of Ember", rarity: "legendary", item_power: 925, affixes: [{ text: "Critical Strike Chance", value: 12.5, min: 8, max: 14, greater: true }] }), ""],
          ["create", "last", id, "Skills", ""],
          ["create", "last", "$5", block("Fireball", { type: "skill", name: "Fireball", kind: "active", rank: 5, bar: 1 }), ""],
          ["create", "last", id, "History", ""],
        ]);
        await chaoz.refresh();
        await chaoz.select(id);
        return { id, inbox };
      });
      const view = page.getByRole("region", { name: "Game Builds" });
      await view.getByText("World Tier 4").waitFor();
      await view.getByText("Band of Ember").waitFor();
      await view.getByRole("region", { name: "Skills" }).getByText("Fireball").waitFor();
      const inbox = view.getByRole("region", { name: "Inbox" });
      await inbox.getByText("2 captures", { exact: false }).waitFor();
      // A ring by hand, with the keys: 7 selects Ring 1, n opens the form of a new item.
      await view.focus();
      await page.keyboard.press("7");
      await page.keyboard.press("n");
      const form = page.getByRole("form", { name: "Item" });
      await form.getByLabel("Name").fill("Hand Ring");
      await form.getByLabel("Item power").fill("5000");
      await form.getByRole("button", { name: "Save" }).click();
      await form.getByRole("alert").getByText("item_power", { exact: false }).waitFor();
      await form.getByLabel("Item power").fill("910");
      await form.locator("fieldset", { hasText: "Affix" }).first().getByRole("button", { name: "Add" }).click();
      await form.getByLabel("Affix 1: text").fill("Critical Strike Chance");
      await form.getByLabel("Affix 1: value").fill("10");
      await form.getByRole("button", { name: "Save" }).click();
      await form.waitFor({ state: "detached" });
      await view.getByText("Hand Ring").waitFor();
      await page.keyboard.press("7");
      await page.keyboard.press("c");
      const table = view.getByRole("region", { name: "Compare Ring 1" });
      await table.getByText("Old: Band of Ember").waitFor();
      assert.equal(await table.locator("tr", { hasText: "Critical Strike Chance" }).locator("td").nth(3).textContent(), "-2.5");
      const rows = await page.evaluate(async (id) => JSON.parse(await chaoz.call("outline", id)), made.id);
      const history = rows.find((r) => r[2] === "History")[0];
      const old = rows.find((r) => r[2].startsWith("Band of Ember"));
      assert.equal(old[1], history, "the old ring is under History");
      assert.match(old[2], /"replaced":"\d{4}-\d\d-\d\d \d\d:\d\d UTC"/);
      assert.ok(rows.some((r) => r[2].startsWith("Hand Ring\n```nyx24\n{") && r[2].includes('"item_power":910')));
      // Delete all parsed: the parsed capture goes for good, not to the trash.
      await inbox.getByRole("button", { name: "Delete all parsed" }).click();
      await inbox.getByText("1 capture", { exact: false }).waitFor();
      const trash = await page.evaluate(() => chaoz.call("noteIds", { filter: "trash" }));
      const box = await page.evaluate(async (id) => JSON.parse(await chaoz.call("outline", id)), made.inbox);
      assert.equal(box.filter((r) => r[2].trim()).length, 2, "the inbox note and one capture");
      assert.ok(!(await page.evaluate(async (ids) => (await chaoz.call("rows", ids)).some((r) => !r.title), trash)), "no empty entry in the trash");
      // The outline of the note stays.
      await page.getByLabel("View", { exact: true }).selectOption("outline");
      await page.locator(".outline .orow", { hasText: "Equipped" }).waitFor();
      await page.evaluate(async (ids) => {
        for (const id of ids) await chaoz.call("trash", id);
        await chaoz.refresh();
      }, [made.id, made.inbox]);
      await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    }
    step("Game Builds shows a profile with its slots, skills and inbox; a ring by hand moves the old one under History, compare shows the change, and Delete all parsed empties the inbox");
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    step("the commands of the outline: letters of one and two keys, undo, Shift and drag selection, duplicate, tasks, hidden done items, depth, focus on a branch with its path, and g o");

    // A checklist (F074): an outline with the tag #list shows the done items under the open ones.
    const shop = await page.evaluate(async () => {
      const id = await chaoz.call("create", "Shop\n- milk\n- eggs\n- bread\n- butter");
      await chaoz.refresh();
      await chaoz.select(id);
      return id;
    });
    await page.keyboard.press("Alt+o");
    await page.waitForFunction(() => chaoz.outline()?.lines.length === 4);
    assert.deepEqual((await outline()).shown, ["Shop", "milk", "eggs", "bread", "butter"]);
    const runCommand = async (title) => {
      await page.keyboard.press("ControlOrMeta+k");
      await page.keyboard.type(title);
      await page.keyboard.press("Enter");
      await settle();
    };
    await runCommand("Make a checklist or an outline");
    await page.waitForFunction(() => chaoz.outline()?.list === true);
    assert.deepEqual(await lines(), ["[open] milk", "[open] eggs", "[open] bread", "[open] butter"], "each plain item is a task");
    await page.locator(".outline .orow", { hasText: "eggs" }).locator(".box").click();
    await settle();
    assert.deepEqual((await outline()).shown, ["Shop", "milk", "bread", "butter", "eggs"]);
    assert.deepEqual(await lines(), ["[open] milk", "[done] eggs", "[open] bread", "[open] butter"], "the order of the store stays");
    // A tick moves the item under the open ones, and the selection stays at the place.
    await page.locator(".outline .orow", { hasText: "milk" }).click();
    await keys("Space");
    assert.deepEqual((await outline()).shown, ["Shop", "bread", "butter", "milk", "eggs"]);
    assert.deepEqual((await outline()).selected, ["bread"]);
    // A box of a done item opens it again: it is back at its place.
    await page.locator(".outline .orow", { hasText: "eggs" }).locator(".box").click();
    await settle();
    assert.deepEqual((await outline()).shown, ["Shop", "eggs", "bread", "butter", "milk"]);
    // Return adds an open task.
    await page.locator(".outline .orow", { hasText: "butter" }).click();
    await keys("Enter");
    await page.keyboard.type("salt");
    await keys("Escape");
    assert.deepEqual(await lines(), ["[done] milk", "[open] eggs", "[open] bread", "[open] butter", "[open] salt"]);
    // Keys right after Return go into the new item, also before its editor is there.
    await page.evaluate(() => {
      const el = document.querySelector(".outline");
      for (const key of ["Enter", "o", "i", "l", "Escape"]) el.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
    });
    await page.waitForFunction(() => chaoz.outline()?.lines.includes("[open] oil") && chaoz.outline()?.editing === null);
    assert.deepEqual(await lines(), ["[done] milk", "[open] eggs", "[open] bread", "[open] butter", "[open] salt", "[open] oil"]);
    await runCommand("Uncheck all items");
    assert.deepEqual((await outline()).shown, ["Shop", "milk", "eggs", "bread", "butter", "salt", "oil"]);
    await page.evaluate(() => chaoz.idle());
    assert.equal(await page.evaluate((id) => chaoz.call("text", id), shop), "Shop\n#list");
    // With hidden Markdown, the title row shows the tag line as badges (F075).
    await page.keyboard.press("Alt+h");
    const outlineBar = page.locator(".outline .tagbar");
    await outlineBar.waitFor();
    assert.deepEqual(await outlineBar.locator(".badge").allTextContents(), ["#list×"]);
    await outlineBar.locator(".add").click();
    await page.keyboard.type("food");
    await page.keyboard.press("Enter");
    await outlineBar.locator(".badge", { hasText: "food" }).waitFor();
    await page.evaluate(() => chaoz.idle());
    assert.equal(await page.evaluate((id) => chaoz.call("text", id), shop), "Shop\n#list #food");
    await page.keyboard.press("Alt+h");
    await page.waitForFunction(() => !document.querySelector(".outline .tagbar"));
    // The command again makes it an outline: the tag goes, and the tasks stay.
    await runCommand("Make a checklist or an outline");
    await page.waitForFunction(() => chaoz.outline()?.list === false && chaoz.outline()?.title === "Shop");
    const withShop = await page.evaluate(() => chaoz.count());
    await page.evaluate(async (id) => {
      await chaoz.idle();
      await chaoz.call("trash", id);
      await chaoz.refresh();
    }, shop);
    await page.waitForFunction((n) => chaoz.count() === n - 1, withShop);
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    step("a checklist: the tag #list shows the done items under the open ones in the order of the store, a tick keeps the selection at its place, Return adds a task, and Uncheck All opens each item");

    await page.setViewportSize({ width: 390, height: 800 });
    assert.ok(await page.locator(".list").isVisible());
    assert.ok(!(await page.locator(".sidebar").isVisible()) && !(await page.locator(".note").isVisible()));
    await page.locator(".list li", { hasText: "Groceries" }).click();
    await page.waitForSelector(".note .cm-content", { state: "visible" });
    assert.ok(!(await page.locator(".list").isVisible()));
    await page.locator(".note .back").click();
    await page.locator(".list .menu").click();
    assert.ok(await page.locator(".sidebar").isVisible());
    await page.locator(".sidebar button", { hasText: "All Notes" }).click();
    assert.ok(await page.locator(".list").isVisible());
    const tracker = await page.evaluate(async () => {
      const id = await chaoz.call("create", "Watch Tracker");
      await chaoz.call("outlineEdit", [
        ["create", "last", id, "TV series", ""],
        ["create", "last", "$0", "Bad Monkey · Apple TV", ""],
        ["create", "last", "$1", "Season 1 · 10 episodes", "open"],
        ["create", "last", "$1", "Season 2 · Confirmed", "open"],
        ["create", "last", "$0", "Lost", ""],
        ["create", "last", "$4", "Season 1", "done"],
        ["create", "last", id, "Movies", ""],
        ["create", "last", "$6", "A film", "open"],
      ]);
      await chaoz.refresh();
      await chaoz.select(id);
      return id;
    });
    const picker = page.getByLabel("View", { exact: true });
    const show = page.locator(".card").filter({ has: page.getByRole("heading", { name: "Bad Monkey", exact: true }) });
    await page.locator(".outline .orow", { hasText: "Season 1 · 10 episodes" }).locator(".box").click();
    await picker.selectOption("watch");
    await show.locator(".next").getByText("Announced", { exact: true }).waitFor();
    assert.equal(await page.locator(".finished").getAttribute("open"), null);
    await show.getByText("All seasons (2)").click();
    await show.locator(".season-row .mark.watched").waitFor();
    await show.locator('input[type="file"]').setInputFiles({
      name: "cover.png",
      mimeType: "image/png",
      buffer: Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==", "base64"),
    });
    await page.waitForFunction(() => document.querySelector(".card img")?.naturalWidth === 1);
    const film = page.locator(".card").filter({ has: page.getByRole("heading", { name: "A film", exact: true }) });
    await film.getByRole("button", { name: "Unwatched", exact: true }).click();
    await film.getByRole("button", { name: "Watched", exact: true }).waitFor();
    await film.getByRole("button", { name: "4 of 5", exact: true }).click();
    await film.locator(".star.on").nth(3).waitFor();
    assert.equal(await film.locator(".star.on").count(), 4);
    await picker.selectOption("outline");
    await page.waitForFunction(() => chaoz.outline()?.lines.some((line) => line.startsWith("  [done] A film")));
    await picker.selectOption("watch");
    await page.evaluate(() => chaoz.idle());
    const trackerRows = await page.evaluate(async (id) => JSON.parse(await chaoz.call("outline", id)), tracker);
    assert.match(trackerRows.find((row) => row[2].startsWith("Bad Monkey"))[2], /\n!\[Cover\]\(att:[a-f0-9]{64}\)$/);
    assert.equal(trackerRows.find((row) => row[2].startsWith("A film"))[2], "A film\nRating: 4/5");
    await page.reload();
    await ready(page);
    await page.evaluate((id) => chaoz.select(id), tracker);
    await show.waitFor();
    await page.waitForFunction(() => document.querySelector(".card img")?.naturalWidth === 1);
    assert.equal(await picker.inputValue(), "watch");
    assert.equal(await page.locator(".cards").evaluate((region) => region.scrollWidth <= region.clientWidth), true);
    await page.evaluate(async (id) => {
      await chaoz.call("trash", id);
      await chaoz.refresh();
    }, tracker);
    step("Watch Tracker reopens with its poster, season states, movie toggle, and rating");

    // The read mode: a note opens for reading, Edit makes it editable.
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.evaluate(() => localStorage.setItem("chaoz-read-mode", "1"));
    await page.reload();
    await ready(page);
    {
      const id = await page.evaluate(async () => {
        const png = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAD0lEQVR42mP8z8DwnwEIAAj+Af7/mYlAAAAAAElFTkSuQmCC"), (c) => c.charCodeAt(0));
        const { hash } = await chaoz.call("attach", png);
        const id = await chaoz.call("create", `Sideboards\n#home\n\n![image.png](att:${hash})\n\n- [ ] Measure the wall`);
        await chaoz.refresh();
        await chaoz.select(id);
        return id;
      });
      const modeButton = page.locator(".note header .mode");
      await modeButton.getByText("Edit", { exact: true }).waitFor();
      assert.equal(await page.locator(".note .cm-content").getAttribute("contenteditable"), "false");
      assert.equal(await page.locator(".cz-formatbar").isVisible(), false);
      assert.equal(await page.locator(".note .cz-tagadd, .note .cz-tagremove").count(), 0);
      assert.equal(await page.locator(".note .cm-line.cz-line-imageOnly").count(), 1);
      assert.ok(!(await page.locator(".note .cm-content").innerText()).includes("image.png"));
      await page.keyboard.type("xyz");
      assert.ok(!(await page.evaluate(() => chaoz.text())).includes("xyz"));
      // A tick of a task works in the read mode.
      await page.locator(".note .cz-taskbox").first().click();
      await page.waitForFunction(() => chaoz.text().includes("- [x] Measure the wall"));
      await modeButton.click();
      await modeButton.getByText("Done", { exact: true }).waitFor();
      assert.equal(await page.locator(".note .cm-content").getAttribute("contenteditable"), "true");
      assert.equal(await page.locator(".cz-formatbar").isVisible(), true);
      await modeButton.click();
      await modeButton.getByText("Edit", { exact: true }).waitFor();
      await page.evaluate(async (i) => (await chaoz.idle(), await chaoz.call("trash", i), await chaoz.refresh()), id);
    }
    {
      // In the read mode the watch tracker has no cover button, and a mark still toggles.
      const id = await page.evaluate(async () => {
        const id = await chaoz.call("create", "Read Tracker");
        await chaoz.call("outlineEdit", [
          ["create", "last", id, "TV series", ""],
          ["create", "last", "$0", "Severance", ""],
          ["create", "last", "$1", "Season 1 · 3 of 9 watched", "open"],
        ]);
        await chaoz.refresh();
        await chaoz.select(id);
        return id;
      });
      await page.getByLabel("View", { exact: true }).selectOption("watch");
      const card = page.locator(".card").filter({ has: page.getByRole("heading", { name: "Severance", exact: true }) });
      await card.locator(".next .progress").waitFor();
      assert.equal(await card.locator(".cover-button").count(), 0);
      await card.locator(".next").getByRole("button", { name: "Partly watched, 3 of 9 episodes" }).click();
      await page.waitForFunction(() => document.querySelector(".finished summary")?.textContent.includes("(1)"));
      await page.evaluate(async (i) => (await chaoz.idle(), await chaoz.call("trash", i), await chaoz.refresh()), id);
    }
    await page.evaluate(() => localStorage.setItem("chaoz-read-mode", "0"));
    await page.reload();
    await ready(page);
    await page.setViewportSize({ width: 390, height: 800 });
    step("the read mode: a note opens for reading with no image address, format bar or + Tag; a task ticks; Edit and Done change the mode; the watch tracker has no cover button and a mark toggles");

    await page.setViewportSize({ width: 1280, height: 800 });
    step("a narrow screen shows one part at a time");

    await page.reload();
    const again = await ready(page);
    const all = ["Week", "Packing list", "Shopping", "Fresh note", "Tasks", "A note with an image", "After the change of the owner", "From the second tab", "Trip to Lisbon", "Groceries", "Reading list"];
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
    console.log(`  FAILED  ${e.message.split("\n").slice(0, 30).join("\n          ")}`);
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
