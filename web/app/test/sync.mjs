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
  return { proc, up, stop: () => new Promise((ok) => (proc.once("exit", ok), proc.kill())) };
}

let failed = 0;
for (const name of names) {
  const [engine, opts] = engines[name];
  const work = fs.mkdtempSync(path.join(os.tmpdir(), `chaoz-sync-${name}-`));
  const data = path.join(work, "server");
  fs.mkdirSync(data);
  const key = execFileSync(bin("chaoz-server"), ["key", "new"]).toString().trim();
  const port = await freePort();
  const origin = `https://localhost:${port}`;
  let server = startServer(data, port, key);
  const contexts = [];
  const step = (text) => console.log(`  ok  ${text}`);
  console.log(`\n=== ${name} ===`);
  const problems = [];
  try {
    await server.up;
    const cert = path.join(data, "tls/cert.pem");
    assert.ok(fs.existsSync(cert), "the certificate of the server");
    const cli = (args, input) => {
      const env = { ...process.env, CHAOZ_STORE: path.join(work, "cli.db"), CHAOZ_VAULT_FILE: path.join(work, "cli-vault.json"), CHAOZ_CA_FILE: cert };
      return execFileSync(bin("chaoz"), args, { env, input, encoding: "utf8" });
    };
    const browser = async (dir) => {
      const ctx = await engine.launchPersistentContext(path.join(work, dir), { ...opts, headless: true, ignoreHTTPSErrors: true, viewport: { width: 1280, height: 800 } });
      contexts.push(ctx);
      // A browser under a test tool is no installed app: the gate gets the answer yes. The
      // second switch gives the page the hook of the tests after the sign-in, too.
      await ctx.addInitScript(() => {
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
    await new Promise((ok) => login.once("exit", ok));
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
    if (name === "webkit") {
      console.log("  --  the second browser is not tested in the WebKit of Playwright");
    } else {
      // A second browser: a new device with an empty store gets the notes and the image.
      const ctx2 = await browser("browser-2");
      const second = await ctx2.newPage();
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
      await second.waitForFunction(() => chaoz.rows().length === 2);
      assert.deepEqual((await second.evaluate(() => chaoz.rows())).sort(), ["From the command line", "Written before the sign-in"]);
      await second.locator(".list li", { hasText: "From the command line" }).click();
      const image = second.locator(".note .cz-image img");
      await image.waitFor({ timeout: 15000 });
      assert.equal(await image.evaluate((i) => i.decode().then(() => i.naturalWidth)), 1);
      step("a second browser signs in with an empty store and gets the notes and the image");
    }

    // The user sees the devices on the account page, and a sign-out ends the connection.
    const account = await ctx.newPage();
    await account.goto(`${origin}/account`);
    const body = await account.textContent("body");
    assert.ok(body.includes("chaoz web") && body.includes("chaoz command-line tool"), "the devices on the account page");
    await account.close();
    await page.locator(".account button", { hasText: "Sign out" }).click();
    await page.waitForFunction(() => !chaoz.sync().signedIn);
    assert.equal((await page.evaluate(() => chaoz.rows())).length, 2);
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
  }
}
console.log(failed ? `\n${failed} browser(s) failed.` : "\nAll browsers pass.");
process.exit(failed ? 1 : 0);
