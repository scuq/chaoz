// Runs the benchmarks of the core and of the editor in Safari, with no tool that controls it:
// Safari allows remote automation only with a setting of the user. The pages measure by
// themselves, send each result to this server, and go to the next step in the same tab.
// Usage: node run-safari.mjs [--items N] [--app Safari] [--ios DEVICE]
// With --ios the page opens in Safari of the iOS Simulator, for example --ios "iPhone 17". The
// simulator runs on the processor of the Mac, so its times are not those of a device.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { start } from "./serve.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const arg = (n, d) => {
  const i = process.argv.indexOf(n);
  return i > 0 ? process.argv[i + 1] : d;
};
const items = arg("--items", "1000000");
const ios = arg("--ios", "");
const app = ios ? `iOS Simulator ${ios}` : arg("--app", "Safari");
// A new directory for each run: a tab of an earlier run can still hold the files of its store.
const dir = `run-${Date.now()}`;
const steps = [`/?post=1&mode=bench&dir=${dir}`, ...Array(6).fill(`/?post=1&mode=start&dir=${dir}`), "/editor/?auto=1", "/?post=1&mode=clean"];
const results = [];
let finish;
const done = new Promise((ok) => (finish = ok));
// A port of its own: Safari can have files of an earlier build in its cache for the other port.
const { server, port } = await start((result) => {
  results.push(result);
  process.stderr.write(`  step ${results.length} of ${steps.length}${result.error ? ": " + result.error.split("\n")[0] : ""}\n`);
  if (result.error || results.length === steps.length) {
    setTimeout(finish, 200);
    return null;
  }
  // A new address each time, so that the browser loads the page again.
  return `${steps[results.length]}&n=${results.length}`;
}, Number(arg("--port", "8766")));
if (ios) {
  const env = { ...process.env, DEVELOPER_DIR: process.env.DEVELOPER_DIR || "/Applications/Xcode.app/Contents/Developer" };
  try {
    execFileSync("xcrun", ["simctl", "boot", ios], { env, stdio: "pipe" });
  } catch (e) {
    if (!String(e.stderr).includes("current state: Booted")) throw e;
  }
  execFileSync("xcrun", ["simctl", "bootstatus", ios], { env, stdio: "ignore" });
  execFileSync("xcrun", ["simctl", "openurl", ios, `http://127.0.0.1:${port}${steps[0]}`], { env });
} else {
  execFileSync("open", ["-a", app, `http://127.0.0.1:${port}${steps[0]}`]);
}
await done;
server.close();

const [core, ...rest] = results;
const starts = rest.filter((r) => r.mode === "start").slice(1);
const editor = rest.find((r) => r.editor);
fs.writeFileSync(path.join(here, `results-${app.toLowerCase().replaceAll(" ", "-")}-${items}.json`), JSON.stringify({ core, starts, editor }, null, 1));
const ms = (x) => x.toFixed(1).padStart(6);
console.log(`\n=== ${app} ===`);
if (core?.benches) {
  console.log(`timers at full resolution: ${core.isolated}`);
  if (core.import_ms) console.log(`import of ${core.import_mb.toFixed(0)} MB: ${(core.import_ms / 1000).toFixed(1)} s`);
  console.log(`storage: ${core.storage_usage_mb.toFixed(0)} MB used of ${core.storage_quota_mb.toFixed(0)} MB, persisted: ${core.persisted}`);
  const row = (n, med, p99, max, budget) =>
    console.log(`${n.padEnd(68)} ${med.toFixed(2).padStart(7)}ms ${p99.toFixed(2).padStart(7)}ms ${max.toFixed(2).padStart(7)}ms ${budget.toFixed(1).padStart(7)}ms  ${p99 <= budget ? "pass" : "FAIL"}`);
  for (const b of core.benches) row(b.name, b.median, b.p99, b.max, b.budget);
  if (starts.length) {
    const v = starts.map((s) => s.navigation_to_ready_ms).sort((a, b) => a - b);
    row("page load until the store is open (no interface)", v[Math.floor(v.length / 2)], v[v.length - 1], v[v.length - 1], 300);
  }
}
if (editor && !editor.error) {
  console.log(editor.agent);
  for (const k of ["hide_off", "hide_on"]) {
    console.log(` hide Markdown characters: ${k === "hide_on" ? "on" : "off"}`);
    for (const [label, c] of Object.entries(editor[k])) {
      if (label.startsWith("open"))
        console.log(`  ${label.padEnd(40)} ${c.parse ? `parse ${ms(c.parse)} ms, ` : ""}first frame median ${ms(c.first_frame)} max ${ms(c.first_frame_max)} ms, styles after ${ms(c.styled)} ms, on screen ${c.onScreen}`);
      else console.log(`  ${label.padEnd(40)} work median ${ms(c.work_median)} p99 ${ms(c.work_p99)} max ${ms(c.work_max)} ms | to the frame median ${ms(c.frame_median)} p99 ${ms(c.frame_p99)} ms`);
    }
  }
}
const clean = results.find((r) => r.mode === "clean");
if (clean) console.log(`store deleted in the browser: ${clean.storage_usage_mb.toFixed(0)} MB left${clean.left.length ? ", held by an other tab: " + clean.left.join(", ") : ""}`);
for (const r of results) if (r.error) console.log(`FAILED: ${r.error}`);
