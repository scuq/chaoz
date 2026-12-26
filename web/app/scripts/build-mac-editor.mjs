// Builds the page of the engine WebEditor of the Mac app and the iOS app (F065, F068, ADR-041,
// ADR-048) from src/host/mac.js: one classic script and one style sheet with the editor and the
// outline of the web client, and the IBM Plex fonts of the app, into
// app/ChaozEditor/Sources/ChaozEditor/WebEditor/. A classic script, because a module script does
// not load from a file address in WKWebView. Vite builds it, for the Svelte of the outline.
// Usage: node scripts/build-mac-editor.mjs
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const app = path.resolve(here, "..");
const root = path.resolve(app, "../..");
const out = path.join(root, "app/ChaozEditor/Sources/ChaozEditor/WebEditor");

await build({
  root: app,
  configFile: false,
  // Not the files of public/: their index.html would replace the page.
  publicDir: false,
  logLevel: "warn",
  plugins: [svelte()],
  build: {
    outDir: out,
    emptyOutDir: false,
    target: "safari18",
    cssCodeSplit: false,
    assetsInlineLimit: 0,
    lib: { entry: path.join(app, "src/host/mac.js"), formats: ["iife"], name: "chaozMac", fileName: () => "editor.js", cssFileName: "editor" },
  },
});
fs.mkdirSync(path.join(out, "fonts"), { recursive: true });
for (const f of fs.readdirSync(path.join(root, "app/Chaoz/Resources/Fonts"))) {
  if (/\.(otf|ttf)$/.test(f)) fs.copyFileSync(path.join(root, "app/Chaoz/Resources/Fonts", f), path.join(out, "fonts", f));
}
console.log(`built ${path.relative(root, out)}`);
