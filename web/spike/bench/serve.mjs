// A static server for the spikes: the page, the WebAssembly module, and the generated store of
// bench/ (target/bench/base-N.db). Usage: node serve.mjs [--items N] [--port P]
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.join(here, "../../..");
const arg = (n, d) => {
  const i = process.argv.indexOf(n);
  return i > 0 ? process.argv[i + 1] : d;
};
const items = arg("--items", "1000000");
const port = Number(arg("--port", "8765"));
const types = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".wasm": "application/wasm", ".css": "text/css", ".json": "application/json", ".md": "text/plain; charset=utf-8" };

export function start() {
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, "http://x");
    let file;
    if (url.pathname === "/base.db") file = path.join(repo, `target/bench/base-${items}.db`);
    else if (url.pathname === "/base.meta") file = path.join(repo, `target/bench/base-${items}.meta`);
    else if (url.pathname.startsWith("/pkg/")) file = path.join(here, "../core-wasm/pkg", url.pathname.slice(5));
    else if (url.pathname.startsWith("/editor/")) file = path.join(here, "../editor/dist", url.pathname.slice(8) || "index.html");
    else file = path.join(here, url.pathname === "/" ? "index.html" : url.pathname.slice(1));
    if (!file.startsWith(repo) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
      res.writeHead(404).end("not found");
      return;
    }
    res.writeHead(200, {
      "content-type": types[path.extname(file)] || "application/octet-stream",
      "content-length": fs.statSync(file).size,
      // Cross-origin isolation gives the timers of the browser their full resolution.
      "cross-origin-opener-policy": "same-origin",
      "cross-origin-embedder-policy": "require-corp",
      // The browser keeps the compiled module only for a response that it can cache.
      "cache-control": url.pathname.startsWith("/base.") ? "no-store" : "max-age=3600",
    });
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((ok) => server.listen(port, "127.0.0.1", () => ok({ server, port })));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  await start();
  console.log(`http://127.0.0.1:${port}/  (store of ${items} items)`);
}
