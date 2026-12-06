// The last step of the build: writes the service worker with the list of the files of the
// build, and a Brotli copy of each file that gets smaller. The server sends the copy to a
// browser that accepts it, to save bandwidth.
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const dist = path.join(root, "dist");

function walk(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(path.join(dir, e.name)) : [path.join(dir, e.name)]));
}

for (const f of walk(dist)) if (f.endsWith(".br") || path.basename(f) === "sw.js") fs.rmSync(f);
const files = walk(dist).map((f) => path.relative(dist, f).split(path.sep).join("/")).sort();
const hash = crypto.createHash("sha256");
for (const f of files) hash.update(f).update(fs.readFileSync(path.join(dist, f)));
const build = hash.digest("hex").slice(0, 16);
// The page is in the cache under the address of the client.
const list = files.map((f) => (f === "index.html" ? "/app/" : `/app/${f}`));
const sw = fs
  .readFileSync(path.join(root, "src/sw.js"), "utf8")
  .replace('"__BUILD__"', JSON.stringify(build))
  .replace('["__FILES__"]', JSON.stringify(list));
if (!sw.includes(build)) throw new Error("src/sw.js has no place for the build");
fs.writeFileSync(path.join(dist, "sw.js"), sw);

let plain = 0;
let small = 0;
for (const f of walk(dist)) {
  const bytes = fs.readFileSync(f);
  plain += bytes.length;
  if (/\.(png|woff2)$/.test(f)) {
    small += bytes.length;
    continue;
  }
  const br = zlib.brotliCompressSync(bytes, { params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11, [zlib.constants.BROTLI_PARAM_SIZE_HINT]: bytes.length } });
  if (br.length < bytes.length * 0.9) {
    fs.writeFileSync(f + ".br", br);
    small += br.length;
  } else small += bytes.length;
}
console.log(`build ${build}: ${files.length + 1} files, ${(plain / 1e6).toFixed(2)} MB, ${(small / 1e6).toFixed(2)} MB with Brotli`);
