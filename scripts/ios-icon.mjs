// Renders app/ChaozMobile/App/AppIcon.svg to the 1024-point icon of the iOS app (F116), in
// Assets.xcassets/AppIcon.appiconset/AppIcon.png. App Store Connect refuses an icon with an
// alpha channel, so the PNG goes through JPEG and back to PNG with sips. Run it after each change
// of the SVG, from the root of the repository:
//     node scripts/ios-icon.mjs
// It needs web/app/node_modules (npm ci in web/app) and the WebKit of Playwright.
import { execFileSync } from "node:child_process";
import { readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const require = createRequire(new URL("../web/app/package.json", import.meta.url));
const { webkit } = require("playwright");
const svg = readFileSync("app/ChaozMobile/App/AppIcon.svg", "utf8");
const out = "app/ChaozMobile/App/Assets.xcassets/AppIcon.appiconset/AppIcon.png";
const shot = join(tmpdir(), `chaoz-icon-${process.pid}.png`);
const jpeg = join(tmpdir(), `chaoz-icon-${process.pid}.jpg`);

const browser = await webkit.launch();
const page = await browser.newPage({ viewport: { width: 1024, height: 1024 }, deviceScaleFactor: 1 });
await page.setContent(`<!doctype html><style>html,body{margin:0;background:#080808}svg{display:block}</style>${svg}`);
await page.screenshot({ path: shot, clip: { x: 0, y: 0, width: 1024, height: 1024 } });
await browser.close();
execFileSync("sips", ["-s", "format", "jpeg", "-s", "formatOptions", "100", shot, "--out", jpeg], { stdio: "ignore" });
execFileSync("sips", ["-s", "format", "png", jpeg, "--out", out], { stdio: "ignore" });
rmSync(shot);
rmSync(jpeg);
console.log(`wrote ${out}`);
