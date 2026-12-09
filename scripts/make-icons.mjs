import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const svg = fs.readFileSync(path.join(repo, "ui/icons/app.svg"), "utf8");
const out = path.join(repo, "src-tauri/icons");
const icoSizes = [16, 24, 32, 48, 64, 128, 256];
const pngs = { "32x32.png": 32, "128x128.png": 128, "128x128@2x.png": 256, "icon.png": 512 };

const browser = await chromium.launch();
const page = await browser.newPage();
async function render(size) {
  await page.setViewportSize({ width: size, height: size });
  await page.setContent(`<html><body style="margin:0;background:transparent">${svg.replace("<svg ", `<svg width="${size}" height="${size}" `)}</body></html>`);
  return page.screenshot({ omitBackground: true, clip: { x: 0, y: 0, width: size, height: size } });
}

const images = [];
for (const size of icoSizes) images.push({ size, data: await render(size) });
for (const [name, size] of Object.entries(pngs)) fs.writeFileSync(path.join(out, name), await render(size));
fs.writeFileSync(path.join(repo, "ui/assets/app.png"), await render(64));
await browser.close();

const header = Buffer.alloc(6 + 16 * images.length);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(images.length, 4);
let offset = header.length;
images.forEach(({ size, data }, index) => {
  const at = 6 + index * 16;
  header.writeUInt8(size >= 256 ? 0 : size, at);
  header.writeUInt8(size >= 256 ? 0 : size, at + 1);
  header.writeUInt16LE(1, at + 4);
  header.writeUInt16LE(32, at + 6);
  header.writeUInt32LE(data.length, at + 8);
  header.writeUInt32LE(offset, at + 12);
  offset += data.length;
});
const ico = Buffer.concat([header, ...images.map((image) => image.data)]);
if (!ico.length) throw new Error("empty icon");
fs.writeFileSync(path.join(out, "icon.ico"), ico);
console.log("Wrote icon.ico (" + icoSizes.join(", ") + ") and " + Object.keys(pngs).join(", "));
