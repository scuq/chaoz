// Runs the benchmarks of the core in real browsers and prints one table for each.
// Usage: node run.mjs [--items N] [--browsers chrome,firefox,webkit] [--reset]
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
const items = arg("--items", "1000000");
const names = arg("--browsers", "chrome,firefox,webkit").split(",");
const engines = {
  chrome: () => [chromium, { channel: "chrome" }],
  firefox: () => [firefox, {}],
  webkit: () => [webkit, {}],
};
const { server, port } = await start();
const base = `http://127.0.0.1:${port}`;
const all = {};

async function load(ctx, mode) {
  const page = await ctx.newPage();
  page.on("console", (m) => m.type() === "error" && console.error("  console:", m.text()));
  await page.goto(`${base}/?mode=${mode}`);
  let shown = 0;
  for (;;) {
    const [result, log] = await page.evaluate(() => [window.__result, document.getElementById("log").textContent]);
    if (mode !== "start" && log.length > shown) {
      process.stderr.write(log.slice(shown));
      shown = log.length;
    }
    if (result) {
      await page.close();
      if (result.error) throw new Error(result.error);
      return result;
    }
    await new Promise((r) => setTimeout(r, 250));
  }
}

for (const name of names) {
  console.log(`\n=== ${name} ===`);
  const [engine, opts] = engines[name]();
  // A profile that stays: the import of the store runs once for each browser and size.
  const profile = path.join(here, `../../../target/spike-profiles/${name}-${items}`);
  let ctx;
  try {
    ctx = await engine.launchPersistentContext(profile, { ...opts, headless: true });
    if (process.argv.includes("--reset")) await load(ctx, "reset");
    const r = await load(ctx, "bench");
    r.version = ctx.browser()?.version();
    // The start: a new page each time. The first one is not counted, as in bench/.
    r.starts = [];
    for (let k = 0; k < 6; k++) {
      const s = await load(ctx, "start");
      if (k > 0) r.starts.push(s);
    }
    all[name] = r;
    console.log(`version ${r.version}, timers at full resolution: ${r.isolated}`);
    if (r.import_ms) console.log(`import of ${r.import_mb.toFixed(0)} MB: ${(r.import_ms / 1000).toFixed(1)} s`);
    console.log(`storage: ${r.storage_usage_mb.toFixed(0)} MB used of ${r.storage_quota_mb.toFixed(0)} MB, persisted: ${r.persisted}`);
    console.log(`${"benchmark".padEnd(68)} ${"median".padStart(9)} ${"p99".padStart(9)} ${"max".padStart(9)} ${"budget".padStart(9)}  result`);
    const row = (n, med, p99, max, budget) =>
      console.log(`${n.padEnd(68)} ${med.toFixed(2).padStart(7)}ms ${p99.toFixed(2).padStart(7)}ms ${max.toFixed(2).padStart(7)}ms ${budget.toFixed(1).padStart(7)}ms  ${p99 <= budget ? "pass" : "FAIL"}`);
    for (const b of r.benches) row(b.name, b.median, b.p99, b.max, b.budget);
    const stat = (f) => {
      const v = r.starts.map(f).sort((a, b) => a - b);
      return [v[Math.floor(v.length / 2)], v[v.length - 1], v[v.length - 1]];
    };
    row("page load until the store is open (no interface)", ...stat((s) => s.navigation_to_ready_ms), 300);
    console.log(`  of that, median: module ${stat((s) => s.wasm_ms)[0].toFixed(1)} ms, file pool ${stat((s) => s.vfs_ms)[0].toFixed(1)} ms, ${r.starts[0].first_open}`);
  } catch (e) {
    console.log(`FAILED: ${e.message.split("\n")[0]}`);
    all[name] = { error: e.message };
  } finally {
    await ctx?.close();
  }
}
fs.writeFileSync(path.join(here, `results-core-${items}.json`), JSON.stringify(all, null, 1));
server.close();
// A budget of principle 1 that breaks fails the build.
const broken = Object.entries(all).flatMap(([name, r]) => (r.error ? [`${name}: ${r.error.split("\n")[0]}`] : r.benches.filter((b) => b.p99 > b.budget).map((b) => `${name}: ${b.name}`)));
if (broken.length) {
  console.log(`\n${broken.length} benchmark(s) broke the budget:\n  ${broken.join("\n  ")}`);
  process.exit(1);
}
console.log("\nAll budgets pass.");
