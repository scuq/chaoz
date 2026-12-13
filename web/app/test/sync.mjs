// The sign-in and the sync of the web client against a real server (F054): chaoz-server from
// target/debug with a new data directory, a browser, and the command-line tool as a second
// device. Build first: web/app/build.sh, then cargo build -p chaoz-server -p chaoz-cli.
// Usage: node test/sync.mjs [--browsers chrome,firefox,webkit]
import { chromium, firefox, webkit } from "playwright";
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import https from "node:https";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repo = path.join(path.dirname(fileURLToPath(import.meta.url)), "../../..");
// The server has the files of the client in its binary: a build after the build of the client.
execFileSync("cargo", ["build", "-p", "chaoz-server", "-p", "chaoz-cli"], { cwd: repo, stdio: "ignore" });
const bin = (name) => path.join(repo, "target/debug", name);
const arg = (n, d) => {
  const i = process.argv.indexOf(n);
  return i > 0 ? process.argv[i + 1] : d;
};
const names = arg("--browsers", "chrome,firefox,webkit").split(",");
const engines = {
  // The certificate of the test server is its own: the browser must take it, also for the service worker.
  chrome: [chromium, { channel: "chrome", args: ["--ignore-certificate-errors"] }],
  firefox: [firefox, {}],
  webkit: [webkit, {}],
};
const PASSWORD = "correct horse battery staple";
const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==", "base64");

const freePort = () =>
  new Promise((ok) => {
    const s = net.createServer().listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => ok(port));
    });
  });

/// The code of an authenticator app for a secret in base32, `ahead` steps after now.
function totp(secret, ahead = 0) {
  const letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let bits = "";
  for (const c of secret.replace(/=+$/, "")) bits += letters.indexOf(c).toString(2).padStart(5, "0");
  const key = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  const step = Buffer.alloc(8);
  step.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000) + ahead));
  const hash = crypto.createHmac("sha1", key).update(step).digest();
  const at = hash[19] & 0x0f;
  return String((hash.readUInt32BE(at) & 0x7fffffff) % 1_000_000).padStart(6, "0");
}

function startServer(data, port, key) {
  const env = {
    ...process.env,
    CHAOZ_SERVER_LISTEN: `127.0.0.1:${port}`,
    CHAOZ_SERVER_DATA_DIR: data,
    CHAOZ_SERVER_PUBLIC_URL: `https://localhost:${port}`,
    CHAOZ_SERVER_MASTER_KEY: key,
    CHAOZ_SERVER_REGISTRATION: "open",
  };
  const proc = spawn(bin("chaoz-server"), [], { env, stdio: ["ignore", "ignore", "pipe"] });
  let errors = "";
  proc.stderr.on("data", (d) => (errors += d));
  const up = new Promise((ok, no) => {
    const end = Date.now() + 20000;
    const tryIt = () => {
      const req = https.get({ host: "127.0.0.1", port, path: "/healthz", rejectUnauthorized: false }, (res) => (res.resume(), res.statusCode === 200 ? ok() : again()));
      req.on("error", again);
    };
    const again = () => (Date.now() > end ? no(new Error(`the server did not start: ${errors}`)) : setTimeout(tryIt, 150));
    tryIt();
  });
  // A server that ended already gives no second exit event.
  const stop = () => (proc.exitCode !== null || proc.signalCode !== null ? Promise.resolve() : new Promise((ok) => (proc.once("exit", ok), proc.kill(), setTimeout(ok, 10000))));
  return { proc, up, stop };
}

// No step waits for ever: a run that takes longer than this ends with the last step it did.
const LIMIT = 8 * 60 * 1000;
let last = "the start";
let failed = 0;
for (const name of names) {
  const watchdog = setTimeout(() => {
    console.log(`  FAILED  ${name}: no end after ${LIMIT / 60000} minutes; the last step that passed: ${last}`);
    process.exit(1);
  }, LIMIT);
  const [engine, opts] = engines[name];
  const work = fs.mkdtempSync(path.join(os.tmpdir(), `chaoz-sync-${name}-`));
  const data = path.join(work, "server");
  fs.mkdirSync(data);
  const key = execFileSync(bin("chaoz-server"), ["key", "new"]).toString().trim();
  const port = await freePort();
  const origin = `https://localhost:${port}`;
  let server = startServer(data, port, key);
  const contexts = [];
  const step = (text) => {
    last = text;
    console.log(`  ok  ${text}`);
  };
  console.log(`\n=== ${name} ===`);
  const problems = [];
  try {
    await server.up;
    const cert = path.join(data, "tls/cert.pem");
    assert.ok(fs.existsSync(cert), "the certificate of the server");
    const cli = (args, input) => {
      const env = { ...process.env, CHAOZ_STORE: path.join(work, "cli.db"), CHAOZ_VAULT_FILE: path.join(work, "cli-vault.json"), CHAOZ_CA_FILE: cert };
      return execFileSync(bin("chaoz"), args, { env, input, encoding: "utf8", timeout: 60000 });
    };
    const browser = async (dir) => {
      const ctx = await engine.launchPersistentContext(path.join(work, dir), { ...opts, headless: true, ignoreHTTPSErrors: true, viewport: { width: 1280, height: 800 } });
      contexts.push(ctx);
      // A browser under a test tool is no installed app: the gate gets the answer yes. The
      // second switch gives the page the hook of the tests after the sign-in, too.
      await ctx.addInitScript(() => {
    // The test types into the notes that it opens: no read mode.
    if (localStorage.getItem("chaoz-read-mode") === null) localStorage.setItem("chaoz-read-mode", "0");
        StorageManager.prototype.persist = async () => true;
        StorageManager.prototype.persisted = async () => true;
        try {
          localStorage.setItem("chaoz-test", "1");
        } catch {}
      });
      return ctx;
    };
    const ready = (page) => page.waitForSelector("html[data-ready]", { state: "attached", timeout: 30000 });
    const synced = (page) => page.waitForFunction(() => window.chaoz && chaoz.sync().signedIn && chaoz.sync().phase === "idle" && !chaoz.sync().pending, null, { timeout: 30000 });
    const watch = (page) => {
      page.on("pageerror", (e) => problems.push(`error: ${e.message}`));

      // A browser writes each answer that is no success to the console: the question for an
      // attachment that the server does not have, and the requests while the server is down.
      page.on("console", (m) => m.type() === "error" && !/favicon|serviceWorker|ServiceWorker|SSL|certificate|ERR_|Failed to load resource/.test(m.text() + m.location().url) && problems.push(`console: ${m.text()}`));
    };

    // An account with a password and an authenticator app, as a user makes it.
    const ctx = await browser("browser-1");
    const page = await ctx.newPage();
    watch(page);
    await page.goto(`${origin}/register`);
    await page.fill('input[name="name"]', "alice");
    await page.fill('input[name="password"]', PASSWORD);
    await page.fill('input[name="password_again"]', PASSWORD);
    await page.press('input[name="password_again"]', "Enter");
    const secret = (await page.textContent("#totp-secret")).trim();
    await page.fill('input[name="code"]', totp(secret));
    await page.press('input[name="code"]', "Enter");
    // The page with the recovery codes: the account is there.
    await page.getByText("Continue to your account").waitFor();

    // The web client: no account yet, then the sign-in through the consent page of the server.
    await page.goto(`${origin}/app/`);
    await ready(page);
    assert.equal(await page.locator(".account [role=status]").textContent(), "The notes are on this device only.");
    await page.keyboard.press("Alt+n");
    await page.waitForFunction(() => document.activeElement?.classList.contains("cm-content"));
    await page.keyboard.type("# Written before the sign-in\n\nThis note is on the device first.");
    await page.evaluate(() => chaoz.idle());
    await page.locator(".account button", { hasText: "Sign in" }).click();
    await page.waitForURL(/\/oauth\/authorize/);
    assert.ok((await page.textContent("body")).includes("chaoz web"));
    await page.locator('button[value="allow"]').click();
    await page.waitForURL(`${origin}/app/`);
    await ready(page);
    await synced(page);
    assert.equal(await page.locator(".account strong").textContent(), "alice");
    assert.equal(await page.locator(".account [role=status]").textContent(), "All notes are on the server.");
    assert.equal(new URL(page.url()).search, "");
    step("the client signs in through the consent page of the server and sends the note that it had");

    // The command-line tool as a second device: its sign-in goes through the same browser.
    const login = spawn(bin("chaoz"), ["login", origin], { env: { ...process.env, CHAOZ_STORE: path.join(work, "cli.db"), CHAOZ_VAULT_FILE: path.join(work, "cli-vault.json"), CHAOZ_CA_FILE: cert }, stdio: ["ignore", "pipe", "pipe"] });
    let said = "";
    login.stdout.on("data", (d) => (said += d));
    login.stderr.on("data", (d) => (said += d));
    const url = await new Promise((ok, no) => {
      const end = Date.now() + 15000;
      const look = () => {
        const m = said.match(/https:\/\/\S+\/oauth\/authorize\S+/);
        if (m) ok(m[0]);
        else if (Date.now() > end) no(new Error(`the command-line tool gave no address: ${said}`));
        else setTimeout(look, 100);
      };
      look();
    });
    const consent = await ctx.newPage();
    await consent.goto(url);
    await consent.locator('button[value="allow"]').click();
    await new Promise((ok, no) => {
      login.once("exit", ok);
      setTimeout(() => (login.kill(), no(new Error(`the login of the command-line tool did not end: ${said}`))), 60000);
    });
    await consent.close();
    cli(["sync"]);
    const first = JSON.parse(cli(["--json", "list"]));
    const titles = (list) => list.map((i) => (i.text ?? i.title ?? "").split("\n")[0]);
    assert.ok(titles(first).some((t) => t.includes("Written before the sign-in")), JSON.stringify(first).slice(0, 300));
    step("the command-line tool signs in as a second device and gets the note of the browser");

    // A change of the other device shows in the browser, with no action of the user.
    cli(["add", "# From the command line\n\nA note of the second device."]);
    const t0 = Date.now();
    cli(["sync"]);
    await page.waitForFunction(() => chaoz.rows().includes("From the command line"), null, { timeout: 15000 });
    const shown = Date.now() - t0;
    assert.ok(shown <= 2000, `the change showed after ${shown} ms`);
    step(`a note of the command-line tool shows in the browser ${shown} ms after its sync starts (budget 2 s)`);

    // A change of the browser reaches the other device, with an image.
    await page.locator(".list li", { hasText: "From the command line" }).click();
    await page.waitForFunction(() => chaoz.text().startsWith("# From the command line"));
    const pasted = await page.evaluate(async (b64) => {
      const v = chaoz.view();
      v.focus();
      v.dispatch({ selection: { anchor: v.state.doc.length } });
      const a = await chaoz.call("attach", Uint8Array.from(atob(b64), (c) => c.charCodeAt(0)));
      const text = `\n\nEdited in the browser. ![dot.png](att:${a.hash})`;
      v.dispatch({ changes: { from: v.state.doc.length, insert: text } });
      await chaoz.idle();
      return a.hash;
    }, png.toString("base64"));
    await synced(page);
    cli(["sync"]);
    const item = JSON.parse(cli(["--json", "list"])).find((i) => JSON.stringify(i).includes("From the command line"));
    const text = cli(["show", item.id]);
    assert.ok(text.includes("Edited in the browser.") && text.includes(`att:${pasted}`), text);
    const file = path.join(work, "cli.db.files", pasted.slice(0, 2), pasted);
    assert.ok(fs.existsSync(file) && fs.readFileSync(file).equals(png), "the attachment on the second device");
    step("an edit of the browser with a pasted image reaches the command-line tool, with the bytes of the image");

    // With no server the client works on, and it sends the changes when the server is back.
    await server.stop();
    await page.locator(".list li", { hasText: "Written before the sign-in" }).click();
    await page.waitForFunction(() => chaoz.text().startsWith("# Written before"));
    await page.evaluate(() => (chaoz.view().focus(), chaoz.view().dispatch({ selection: { anchor: chaoz.view().state.doc.length } })));
    await page.keyboard.type(" Written with no server.");
    await page.evaluate(() => chaoz.idle());
    await page.waitForFunction(() => chaoz.sync().phase === "offline" && chaoz.sync().pending, null, { timeout: 30000 });
    assert.equal(await page.locator(".account [role=status]").textContent(), "No connection. Changes wait on this device.");
    server = startServer(data, port, key);
    await server.up;
    await page.locator(".account button", { hasText: "Sync now" }).click();
    await synced(page);
    cli(["sync"]);
    const offline = JSON.parse(cli(["--json", "list"])).find((i) => JSON.stringify(i).includes("Written before the sign-in"));
    assert.ok(cli(["show", offline.id]).includes("Written with no server."));
    step("with no server the client keeps the changes and says so, and sends them when the server is back");

    // Not in the WebKit of Playwright: there two profiles share the files of a site, so the
    // second browser would be the first device again, and a context with no profile has no OPFS.
    // The second browser of alice, also for the large attachment below.
    let second = null;
    if (name === "webkit") {
      console.log("  --  the second browser is not tested in the WebKit of Playwright");
    } else {
      // A second browser: a new device with an empty store gets the notes and the image.
      const ctx2 = await browser("browser-2");
      second = await ctx2.newPage();
      watch(second);
      await second.goto(`${origin}/app/`);
      await ready(second);
      await second.locator(".account button", { hasText: "Sign in" }).click();
      await second.waitForURL(/\/login/);
      await second.fill('input[name="name"]', "alice");
      await second.fill('input[name="password"]', PASSWORD);
      await second.fill('input[name="code"]', totp(secret, 1));
      await second.press('input[name="code"]', "Enter");
      await second.waitForURL(/\/oauth\/authorize/);
      await second.locator('button[value="allow"]').click();
      await second.waitForURL(`${origin}/app/`);
      await ready(second);
      await synced(second);
      // The three welcome notes of the new account (F062) and the two notes of the devices.
      await second.waitForFunction(() => chaoz.rows().length === 5);
      assert.deepEqual((await second.evaluate(() => chaoz.rows())).sort(), ["Connect ChatGPT or Claude", "From the command line", "Welcome to chaoz", "Welcome: the outline #welcome", "Written before the sign-in"]);
      await second.locator(".list li", { hasText: "From the command line" }).click();
      const image = second.locator(".note .cz-image img");
      await image.waitFor({ timeout: 15000 });
      assert.equal(await image.evaluate((i) => i.decode().then(() => i.naturalWidth)), 1);
      step("a second browser signs in with an empty store and gets the notes and the image");
    }

    // Shares, read-only notes, versions, refused changes, and a large attachment (F057). A
    // second user, bob, has a browser of his own. Not in the WebKit of Playwright: there two
    // profiles share the files of a site.
    if (name === "webkit") {
      console.log("  --  shares and versions are not tested in the WebKit of Playwright");
    } else {
      const bobCtx = await browser("browser-bob");
      const bob = await bobCtx.newPage();
      watch(bob);
      await bob.goto(`${origin}/register`);
      await bob.fill('input[name="name"]', "bob");
      await bob.fill('input[name="password"]', PASSWORD);
      await bob.fill('input[name="password_again"]', PASSWORD);
      await bob.press('input[name="password_again"]', "Enter");
      const bobSecret = (await bob.textContent("#totp-secret")).trim();
      await bob.fill('input[name="code"]', totp(bobSecret));
      await bob.press('input[name="code"]', "Enter");
      await bob.getByText("Continue to your account").waitFor();
      await bob.goto(`${origin}/app/`);
      await ready(bob);
      await bob.locator(".account button", { hasText: "Sign in" }).click();
      await bob.waitForURL(/\/oauth\/authorize/);
      await bob.locator('button[value="allow"]').click();
      await bob.waitForURL(`${origin}/app/`);
      await ready(bob);
      await synced(bob);

      // Alice shares a note with bob, read-only.
      const plan = await page.evaluate(async () => {
        const id = await chaoz.call("create", "# Plan\n\nThe plan of alice.");
        await chaoz.refresh();
        await chaoz.select(id);
        return id;
      });
      await synced(page);
      await page.locator(".note header button", { hasText: "Share" }).click();
      const sheet = page.locator("dialog.share");
      await sheet.getByText("Only you have this note.").waitFor();
      await sheet.locator('input[aria-label="The name of a user"]').fill("bob");
      await sheet.locator("form button").click();
      await sheet.getByText("You share this note.").waitFor();
      assert.equal(await sheet.locator('select[aria-label="The role of bob"]').inputValue(), "read");
      await sheet.locator(".end button").click();
      await bob.waitForFunction(() => chaoz.rows().includes("Plan"), null, { timeout: 15000 });
      assert.ok((await bob.locator(".list li", { hasText: "Plan" }).textContent()).includes("alice · read-only"));
      await bob.locator(".list li", { hasText: "Plan" }).click();
      await bob.waitForFunction(() => chaoz.text().startsWith("# Plan") && chaoz.meta().readOnly);
      assert.equal((await bob.locator(".note header .shared").textContent()).trim(), "alice shares this note with you. You can read it.");
      await bob.evaluate(() => (chaoz.view().focus(), chaoz.view().dispatch({ selection: { anchor: chaoz.view().state.doc.length } })));
      await bob.keyboard.type(" Bob types here.");
      await bob.keyboard.press("Alt+t");
      assert.equal(await bob.evaluate(() => chaoz.text()), "# Plan\n\nThe plan of alice.");
      await page.waitForFunction(() => document.querySelector(".note header .shared")?.textContent.trim() === "Shared with 1 user", null, { timeout: 15000 });
      step("the owner shares a note read-only through the dialog: the member sees who shares it and cannot change the text");

      // An outline that alice shares read-only (F058): bob sees it and changes nothing, and the
      // changes of alice come to him.
      const trip = await page.evaluate(async () => {
        const id = await chaoz.call("create", "Trip");
        await chaoz.call("outlineEdit", [["create", "last", id, "tickets", ""], ["create", "last", id, "hotel", ""], ["create", "last", "$1", "two nights", ""]]);
        await chaoz.refresh();
        await chaoz.select(id);
        return id;
      });
      // The server has the note after a sync, then alice shares it.
      await synced(page);
      await page.evaluate((id) => chaoz.call("share", id, "bob", "read"), trip);
      await bob.waitForFunction(() => chaoz.rows().includes("Trip"), null, { timeout: 15000 });
      await bob.locator(".list li", { hasText: "Trip" }).click();
      await bob.waitForFunction(() => chaoz.outline()?.lines.length === 3 && chaoz.meta().readOnly, null, { timeout: 15000 });
      for (const k of ["Enter", "Tab", "Delete", "F2", "Space", "Alt+o"]) await bob.keyboard.press(k);
      await bob.locator(".outline .orow", { hasText: "hotel" }).dblclick();
      await bob.keyboard.type("x");
      assert.deepEqual(await bob.evaluate(() => [chaoz.outline().lines, chaoz.outline().editing]), [["tickets", "hotel", "  two nights"], null]);
      await page.keyboard.press("Enter");
      await page.keyboard.type("passport");
      await page.keyboard.press("Escape");
      await page.evaluate(() => chaoz.idle());
      await synced(page);
      await bob.waitForFunction(() => chaoz.outline()?.lines.join("|") === "tickets|passport|hotel|  two nights", null, { timeout: 15000 });
      // The next steps work on the note Plan.
      await page.evaluate((id) => chaoz.select(id), plan);
      await bob.locator(".list li", { hasText: "Plan" }).click();
      await bob.waitForFunction(() => chaoz.text().startsWith("# Plan"));
      step("an outline that the owner shares read-only: the member sees it, no key changes it, and a new item of the owner comes to the member");

      // Alice saves a version, makes bob an editor, and bob edits.
      await page.locator(".note header button", { hasText: "History" }).click();
      const history = page.locator("dialog.history");
      await history.locator("button", { hasText: "Save version" }).click();
      await history.getByText(/Saved as version \d+\.|did not change/).waitFor().catch(async (e) => {
        throw new Error(`${e.message.split("\n")[0]}: ${await history.innerText()}`);
      });
      const saved = (await page.evaluate((id) => chaoz.call("versions", id), plan))[0].seq;
      await history.locator(".end button", { hasText: "Close" }).click();
      await page.evaluate((id) => chaoz.call("share", id, "bob", "write"), plan);
      await bob.waitForFunction(() => !chaoz.meta().readOnly, null, { timeout: 15000 });
      assert.ok((await bob.locator(".list li", { hasText: "Plan" }).textContent()).includes("alice · can edit"));
      await bob.evaluate(() => (chaoz.view().focus(), chaoz.view().dispatch({ selection: { anchor: chaoz.view().state.doc.length } })));
      await bob.keyboard.type(" Bob was here.");
      await bob.evaluate(() => chaoz.idle());
      await synced(bob);
      await page.waitForFunction(() => chaoz.text().endsWith(" Bob was here."), null, { timeout: 15000 });
      step("the owner makes the member an editor, and the change of the member shows in the note of the owner");

      // The history: the versions with their authors, a version, the comparison, and a restore.
      await page.locator(".note header button", { hasText: "History" }).click();
      await history.locator("li").first().waitFor();
      const versions = await page.evaluate((id) => chaoz.call("versions", id), plan);
      const at = versions.findIndex((v) => v.seq === saved);
      assert.ok(at >= 0, JSON.stringify(versions));
      await history.locator("li").nth(at).click();
      await history.locator(".version pre").waitFor();
      assert.equal((await history.locator(".version pre").textContent()).trim(), "# Plan\n\nThe plan of alice.");
      await history.getByLabel("Compare with the note now").check();
      await history.locator(".diff .added").first().waitFor();
      assert.ok((await history.locator(".diff .added").allTextContents()).join("").includes("Bob was here."));
      await history.locator("button", { hasText: "Restore this version" }).click();
      await history.getByText("Restored.").waitFor();
      await history.locator(".end button", { hasText: "Close" }).click();
      await page.waitForFunction(() => chaoz.text() === "# Plan\n\nThe plan of alice.");
      await synced(page);
      await bob.waitForFunction(() => chaoz.text() === "# Plan\n\nThe plan of alice.", null, { timeout: 15000 });
      step("the history lists the versions, shows one and its change from now, and a restore reaches the member");

      // Alice makes bob a reader again. A change of bob before he hears of it: the server
      // refuses it, the client takes it back, and bob sees why.
      // Bob has no network, so he does not hear of the change of his role.
      await bobCtx.setOffline(true);
      await page.evaluate((id) => chaoz.call("share", id, "bob", "read"), plan);
      await bob.evaluate(() => (chaoz.view().focus(), chaoz.view().dispatch({ selection: { anchor: chaoz.view().state.doc.length } })));
      await bob.keyboard.type(" Too late.");
      await bob.evaluate(() => chaoz.idle());
      assert.ok((await bob.evaluate(() => chaoz.text())).endsWith(" Too late."));
      await bobCtx.setOffline(false);
      await bob.evaluate(() => chaoz.call("syncNow"));
      await bob.waitForFunction(() => chaoz.notice().includes("The server refused your change"), null, { timeout: 15000 });
      await bob.waitForFunction(() => chaoz.text() === "# Plan\n\nThe plan of alice." && chaoz.meta().readOnly, null, { timeout: 15000 });
      assert.ok((await bob.locator(".notice").textContent()).includes('"Plan"'));
      await bob.locator(".notice button").click();
      step("a change that the server refuses comes back with a message to the member, and the note is read-only");

      // Bob leaves the note.
      await bob.locator(".note header button", { hasText: "Share" }).click();
      const bobSheet = bob.locator("dialog.share");
      await bobSheet.getByText("alice shares this note with you. You can read it.").waitFor();
      await bobSheet.locator("button", { hasText: "Leave note" }).click();
      await bobSheet.locator("button", { hasText: /^Leave$/ }).click();
      await bob.waitForFunction(() => !chaoz.rows().includes("Plan"));
      // The server tells the owner at the next sync.
      await page.evaluate(() => chaoz.call("syncNow"));
      await page.waitForFunction(() => document.querySelector(".note header .shared") === null || document.querySelector(".note header .shared").textContent.trim() !== "Shared with 1 user", null, { timeout: 15000 });
      step("the member leaves the note, and it goes from his device");

      // A large attachment: it does not come with a sync, and comes when the note opens.
      const big = await page.evaluate(async () => {
        const bytes = new Uint8Array(17 * 1024 * 1024);
        for (let i = 0; i < bytes.length; i += 65536) crypto.getRandomValues(bytes.subarray(i, i + 65536));
        bytes.set([0x89, 0x50, 0x4e, 0x47], 0);
        const a = await chaoz.call("attach", bytes);
        await chaoz.call("create", `# Big file\n\n[big.bin](att:${a.hash})`);
        await chaoz.refresh();
        return a.hash;
      });
      await synced(page);
      await second.locator(".account button", { hasText: "Sync now" }).click();
      await second.waitForFunction(() => chaoz.rows().includes("Big file"), null, { timeout: 30000 });
      await synced(second);
      assert.equal(await second.evaluate((h) => chaoz.call("attachment", h), big), undefined);
      await second.locator(".list li", { hasText: "Big file" }).click();
      await second.waitForFunction(async (h) => (await chaoz.call("attachment", h))?.size === 17 * 1024 * 1024, big, { timeout: 60000, polling: 500 });
      step("an attachment of 17 MB does not come with the sync, and comes when its note opens");
    }

    // Settings (F064): the theme and the text apply at once and stay after a reload.
    await page.locator(".account button", { hasText: "Settings" }).click();
    const settings = page.locator("dialog.settings");
    await settings.locator("#set-theme").selectOption("light");
    await settings.locator("#set-size").fill("20");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "light");
    assert.equal(await page.evaluate(() => getComputedStyle(document.querySelector(".cm-scroller") ?? document.body).getPropertyValue("--reading-size").trim()), "20px");
    step("Settings change the theme and the font size at once");

    // An AI endpoint from the web client, as in the app: make, token, an agent call, log, off, delete.
    await settings.locator("#ep-name").fill("Claude");
    await settings.getByLabel("Can change notes").check();
    await settings.getByRole("button", { name: "Make Endpoint" }).click();
    await settings.locator('li[data-endpoint="Claude"]').waitFor();
    assert.ok((await settings.locator('li[data-endpoint="Claude"] .meta').textContent()).includes("All notes · read, write"));
    const ep = (await page.evaluate(() => chaoz.call("endpoints")))[0];
    await settings.locator('li[data-endpoint="Claude"]').getByRole("button", { name: "New Token…" }).click();
    const agentToken = await settings.getByLabel("The token").inputValue();
    assert.ok(agentToken.length > 20);
    await settings.getByRole("button", { name: "Close", exact: true }).first().click();
    const answers = await page.evaluate(
      async ([id, t]) => {
        const send = (body) => fetch(`/mcp/${id}`, { method: "POST", headers: { authorization: `Bearer ${t}`, "content-type": "application/json", accept: "application/json, text/event-stream" }, body: JSON.stringify(body) }).then((r) => r.status);
        return [
          await send({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-06-18", clientInfo: { name: "test-agent" } } }),
          await send({ jsonrpc: "2.0", id: 2, method: "tools/call", params: { name: "list_notes", arguments: {} } }),
        ];
      },
      [ep.id, agentToken],
    );
    assert.deepEqual(answers, [200, 200]);
    await settings.locator('li[data-endpoint="Claude"]').getByRole("button", { name: "Show Log" }).click();
    assert.match(await settings.locator("pre.log").textContent(), /list_notes/);
    await settings.getByLabel("Claude is on").uncheck();
    await page.waitForFunction(async () => (await chaoz.call("endpoints"))[0].enabled === false);
    step("an endpoint made in Settings gives a token, an agent calls it, the log shows the call, and the switch turns it off");

    // F083: Edit loads the endpoint into the form; the changed scope and the mark tag show, and the address stays.
    await settings.locator('li[data-endpoint="Claude"]').getByRole("button", { name: "Edit" }).click();
    assert.equal(await settings.locator("#ep-name").inputValue(), "Claude");
    await settings.locator("#ep-scope").selectOption("tag");
    await settings.getByLabel("The tag").fill("ai");
    await settings.locator("#ep-mark").fill("#ai-assisted");
    await settings.getByRole("button", { name: "Save Changes" }).click();
    await settings.getByRole("button", { name: "Make Endpoint" }).waitFor();
    await page.waitForFunction(async () => (await chaoz.call("endpoints"))[0].mark === "ai-assisted");
    assert.ok((await settings.locator('li[data-endpoint="Claude"] .meta').textContent()).includes("#ai · read, write, marks #ai-assisted"));
    const changed = (await page.evaluate(() => chaoz.call("endpoints")))[0];
    assert.deepEqual([changed.id, changed.url, changed.enabled, changed.has_token], [ep.id, ep.url, false, true]);
    step("Edit changes the scope and the mark tag of an endpoint, and its address and token stay");

    // The account page shows from where the agent connected.
    const own = await ctx.newPage();
    await own.goto(`${origin}/account`);
    assert.ok((await own.textContent("#connections")).includes("test-agent"));
    await own.close();
    await settings.locator('li[data-endpoint="Claude"]').getByRole("button", { name: "Delete" }).click();
    await settings.locator(".confirm").getByRole("button", { name: "Delete" }).click();
    await settings.getByText("No endpoint yet.").waitFor();
    await page.reload();
    await ready(page);
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "light");
    step("the account page shows the agent with its name, the endpoint goes, and the settings stay after a reload");

    // The user sees the devices on the account page, and a sign-out ends the connection.
    const account = await ctx.newPage();
    await account.goto(`${origin}/account`);
    const body = await account.textContent("body");
    assert.ok(body.includes("chaoz web") && body.includes("chaoz command-line tool"), "the devices on the account page");
    await account.close();
    await page.locator(".account button", { hasText: "Sign out" }).click();
    const kept = (await page.evaluate(() => chaoz.rows())).length;
    await page.waitForFunction(() => !chaoz.sync().signedIn);
    assert.equal((await page.evaluate(() => chaoz.rows())).length, kept);
    assert.equal(await page.locator(".account [role=status]").textContent(), "The notes are on this device only.");
    step("the account page lists the devices, and after a sign-out the notes stay on the device");

    assert.deepEqual(problems, []);
    step("no error in the pages");
  } catch (e) {
    failed++;
    console.log(`  FAILED  ${e.message.split("\n").slice(0, 8).join("\n          ")}`);
    for (const p of problems) console.log(`          ${p}`);
    // What the server wrote about the accounts and the connections.
    try {
      console.log(execFileSync(bin("chaoz-server"), ["audit"], { env: { ...process.env, CHAOZ_SERVER_DATA_DIR: data, CHAOZ_SERVER_MASTER_KEY: key }, encoding: "utf8" }).split("\n").slice(0, 25).map((l) => `          audit: ${l}`).join("\n"));
    } catch {}
    for (const c of contexts) for (const p of c.pages()) console.log(`          page ${p.url()}: ${JSON.stringify(await p.evaluate(() => [window.chaoz?.sync(), document.querySelector(".account")?.innerText, document.body?.innerText.slice(-160)]).catch(() => ""))}`);
  } finally {
    for (const c of contexts) await c.close().catch(() => {});
    await server.stop().catch(() => {});
    fs.rmSync(work, { recursive: true, force: true });
    clearTimeout(watchdog);
  }
}
console.log(failed ? `\n${failed} browser(s) failed.` : "\nAll browsers pass.");
process.exit(failed ? 1 : 0);
