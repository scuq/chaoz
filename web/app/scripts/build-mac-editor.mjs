// Builds the page of the engine WebEditor of the Mac app (F065) from src/host/mac.js: one classic
// script and one style sheet, with the IBM Plex fonts of the app, into
// app/ChaozEditor/Sources/ChaozEditor/WebEditor/. A classic script, because a module script does
// not load from a file address in WKWebView.
// Usage: node scripts/build-mac-editor.mjs
import { build } from "esbuild";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../../..");
const out = path.join(root, "app/ChaozEditor/Sources/ChaozEditor/WebEditor");

await build({
  entryPoints: [path.join(here, "../src/host/mac.js")],
  bundle: true,
  format: "iife",
  target: "safari18",
  minify: true,
  outfile: path.join(out, "editor.js"),
  logLevel: "warning",
});
fs.mkdirSync(path.join(out, "fonts"), { recursive: true });
for (const f of fs.readdirSync(path.join(root, "app/Chaoz/Resources/Fonts"))) {
  if (f.endsWith(".otf")) fs.copyFileSync(path.join(root, "app/Chaoz/Resources/Fonts", f), path.join(out, "fonts", f));
}
console.log(`built ${path.relative(root, out)}`);
