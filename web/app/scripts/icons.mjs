// Draws the PNG icons of the web app from public/icon.svg with a browser. Run it after a change
// of the icon: node scripts/icons.mjs. The PNG files are in the repository.
import { chromium } from "playwright";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const pub = path.join(path.dirname(fileURLToPath(import.meta.url)), "../public");
const svg = fs.readFileSync(path.join(pub, "icon.svg"), "utf8");
const browser = await chromium.launch({ channel: "chrome" });
for (const size of [180, 192, 512]) {
  const page = await browser.newPage({ viewport: { width: size, height: size } });
  await page.setContent(`<style>html,body{margin:0}svg{display:block;width:${size}px;height:${size}px}</style>${svg}`);
  await page.screenshot({ path: path.join(pub, `icon-${size}.png`) });
  await page.close();
}
await browser.close();
