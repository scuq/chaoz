// A static server for the benchmarks: the page, the core of the web client with its benchmarks
// (web/app/core/pkg-bench, from web/app/build.sh --bench), and the generated store of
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
const defaultPort = Number(arg("--port", "8765"));
const types = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".wasm": "application/wasm", ".css": "text/css", ".json": "application/json", ".webmanifest": "application/manifest+json", ".md": "text/plain; charset=utf-8" };

/// `onResult` gets each result that a page sends by itself, and returns the next address for
/// that page or nothing. For a browser that no tool can control (run-safari.mjs).
export function start(onResult, port = defaultPort) {
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, "http://x");
    if (req.method === "POST" && url.pathname === "/result") {
      let body = "";
      req.on("data", (d) => (body += d));
      req.on("end", () => {
        const next = onResult ? onResult(JSON.parse(body)) : null;
        res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify({ next: next || null }));
      });
      return;
    }
    let file;
    if (url.pathname === "/base.db") file = path.join(repo, `target/bench/base-${items}.db`);
    else if (url.pathname === "/base.meta") file = path.join(repo, `target/bench/base-${items}.meta`);
    else if (url.pathname.startsWith("/pkg/")) file = path.join(here, "../../app/core/pkg-bench", url.pathname.slice(5));
    else if (url.pathname.startsWith("/editor/")) file = path.join(here, "../editor/dist", url.pathname.slice(8) || "index.html");
    else file = path.join(here, url.pathname === "/" ? "index.html" : url.pathname.slice(1));
    if (!file.startsWith(repo) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
      res.writeHead(404).end("not found");
      return;
    }
    const stat = fs.statSync(file);
    const etag = `"${stat.size}-${stat.mtimeMs}"`;
    if (req.headers["if-none-match"] === etag) {
      res.writeHead(304, { etag, "cache-control": "no-cache" }).end();
      return;
    }
    res.writeHead(200, {
      "content-type": types[path.extname(file)] || "application/octet-stream",
      "content-length": stat.size,
      etag,
      // Cross-origin isolation gives the timers of the browser their full resolution.
      "cross-origin-opener-policy": "same-origin",
      "cross-origin-embedder-policy": "require-corp",
      // The browser keeps the compiled module only for a response that it can cache. It asks
      // each time if the file changed, so that a new build is never mixed with an old one.
      "cache-control": url.pathname.startsWith("/base.") ? "no-store" : "no-cache",
    });
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((ok) => server.listen(port, "127.0.0.1", () => ok({ server, port })));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { port } = await start();
  console.log(`http://127.0.0.1:${port}/  (store of ${items} items)`);
}
