// A server for the tests of the web client: the files of dist under /app/, with the headers
// that chaoz-server sends (server/src/client.rs). The address is http://127.0.0.1, which a
// browser takes as secure, so the tests need no certificate.
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const dist = path.join(here, "../dist");
// The policy of the server, so that the tests run with it.
const policy = fs
  .readFileSync(path.join(here, "../../../server/src/client.rs"), "utf8")
  .match(/pub const POLICY: &str = "([^"]*)\\\n([^"]*)";/)
  .slice(1)
  .join("");
const types = { html: "text/html; charset=utf-8", js: "text/javascript; charset=utf-8", css: "text/css; charset=utf-8", wasm: "application/wasm", webmanifest: "application/manifest+json", svg: "image/svg+xml", png: "image/png", otf: "font/otf" };

export function start(port = 0) {
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, "http://x");
    if (!url.pathname.startsWith("/app/")) return res.writeHead(404).end();
    const name = url.pathname.slice(5) || "index.html";
    let file = path.join(dist, name);
    if (!file.startsWith(dist) || !fs.existsSync(file) || name.endsWith(".br")) return res.writeHead(404).end();
    const headers = {
      "content-type": types[name.split(".").pop()] || "application/octet-stream",
      "cache-control": name.startsWith("assets/") ? "public, max-age=31536000, immutable" : "no-cache",
      "content-security-policy": policy,
      "x-content-type-options": "nosniff",
      vary: "Accept-Encoding",
    };
    if (name === "index.html") {
      // As the server: a new value in the page and in the style rule of its policy.
      const nonce = crypto.randomBytes(16).toString("base64");
      headers["content-security-policy"] = policy.replace("style-src 'self'", `style-src 'self' 'nonce-${nonce}'`);
      res.writeHead(200, headers);
      return res.end(fs.readFileSync(file, "utf8").replaceAll("__CSP_NONCE__", nonce));
    }
    if (/\bbr\b/.test(req.headers["accept-encoding"] || "") && fs.existsSync(file + ".br")) {
      file += ".br";
      headers["content-encoding"] = "br";
    }
    res.writeHead(200, headers);
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((ok) => server.listen(port, "127.0.0.1", () => ok({ server, port: server.address().port, policy })));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { port } = await start(Number(process.argv[2] || 8770));
  console.log(`http://127.0.0.1:${port}/app/`);
}
