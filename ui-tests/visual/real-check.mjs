import fs from "node:fs";
import path from "node:path";

const { chromium } = await import("playwright");
const out = path.resolve(process.argv[2] || "real-shots");
const port = process.argv[3] || "9333";
fs.mkdirSync(out, { recursive: true });

const browser = await chromium.connectOverCDP("http://127.0.0.1:" + port);
const page = browser.contexts().flatMap((context) => context.pages()).find((item) => item.url().includes("index.html") || item.url().startsWith("http://tauri.localhost"));
if (!page) throw new Error("Fit's window was not found on the debugging port.");
const errors = [];
page.on("pageerror", (error) => errors.push(error.message));
page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
const notes = [];

const size = await page.evaluate(() => [window.innerWidth, window.innerHeight]);
const snap = async (name, settle = 600) => {
  await page.waitForTimeout(settle);
  const file = path.join(out, `${name}.png`);
  await page.screenshot({ path: file });
  const found = await page.evaluate(() => {
    const items = [];
    const doc = document.scrollingElement;
    if (doc.scrollWidth > window.innerWidth + 1) items.push("page scrolls sideways");
    for (const node of document.querySelectorAll(".tile-name, .index-name, .shelf-title, .entry *, .setting *")) {
      const box = node.getBoundingClientRect();
      if (box.width && node.scrollWidth > node.clientWidth + 1 && getComputedStyle(node).textOverflow !== "ellipsis" && getComputedStyle(node).overflowX !== "visible")
        items.push("clipped: " + node.textContent.trim().slice(0, 50));
    }
    for (const image of document.querySelectorAll("img")) {
      const box = image.getBoundingClientRect();
      if (box.width && box.top < window.innerHeight && image.complete && !image.naturalWidth) items.push("broken image in " + (image.closest("[data-key]")?.dataset.key || image.parentElement?.className));
    }
    return [...new Set(items)].slice(0, 20);
  });
  notes.push(...found.map((item) => `${name}: ${item}`));
  console.log(file);
};

const counts = await page.evaluate(() => ({
  tiles: document.querySelectorAll("#shelves .tile").length,
  rows: document.querySelectorAll("#game-index .nav-row").length,
  status: document.getElementById("status")?.textContent,
}));
console.log(`Window ${size[0]}x${size[1]}, ${counts.tiles} covers, ${counts.rows} sidebar rows, status "${counts.status}"`);

await page.evaluate(() => import("./library.js").then((module) => module.showGrid()));
await page.evaluate(() => document.querySelectorAll("dialog[open]").forEach((dialog) => dialog.close()));
await page.evaluate(() => { document.querySelector("main").scrollTop = 0; });
await snap("home");

const placeholders = await page.evaluate(() => [...document.querySelectorAll("#shelves .art[data-placeholder]")].map((art) => art.querySelector(".art-title")?.textContent || "(no title)"));
console.log("Placeholders: " + (placeholders.join(", ") || "none"));
const badged = await page.evaluate(() => [...document.querySelectorAll("#shelves .tile")].filter((tile) => tile.querySelector(".cover-badge:not(.ready-everywhere)")).length);
console.log("Covers with badges: " + badged);
const edges = () => page.evaluate(() => ({ search: document.querySelector(".title-search")?.getBoundingClientRect().left, cover: document.querySelector("#shelves .tile")?.getBoundingClientRect().left }));
const aligned = async (label) => {
  const found = await edges();
  if (found.cover != null && Math.abs(found.search - found.cover) > 1) notes.push(`${label}: search ${found.search} vs first cover ${found.cover}`);
};
await aligned("home");
const mine = await page.evaluate(() => [...document.querySelectorAll("#game-index .nav-row[data-drop-collection]")].map((row) => row.dataset.collection));
if (mine.length) {
  await page.evaluate((id) => document.querySelector(`#game-index .nav-row[data-collection="${id}"]`).click(), mine[0]);
  await aligned("collection");
  await snap("collection");
  const row = page.locator(`#game-index .nav-row[data-collection="${mine[0]}"]`);
  await row.evaluate((node) => {
    const box = node.getBoundingClientRect();
    node.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: box.left + 40, clientY: box.top + box.height / 2 }));
  });
  await snap("collection-menu", 300);
  await page.keyboard.press("Escape");
  const tile = page.locator("#shelves .tile").first();
  if (await tile.count()) {
    await tile.evaluate((node) => {
      const box = node.getBoundingClientRect();
      node.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: box.left + 60, clientY: box.top + 80 }));
    });
    await page.waitForTimeout(400);
    await page.evaluate(() => document.querySelector('#game-menu [data-action="collection-open"]').click());
    await snap("collection-checklist", 300);
    await page.keyboard.press("Escape");
  }
  await page.evaluate(() => document.querySelector("#game-index .nav-row").click());
}
await page.click("#collapse");
await aligned("sidebar hidden");
await snap("sidebar-hidden");
await page.click("#collapse");

await page.evaluate(() => {
  const tile = document.querySelector("#shelves .tile");
  tile?.click();
  document.querySelector("main").scrollTop = 0;
});
await snap("game");

await page.evaluate(() => import("./settings.js").then((module) => module.openSettings("overview")));
await snap("settings-overview", 1500);
for (const panel of ["library", "streaming", "deck", "about"]) {
  await page.evaluate((panel) => import("./settings.js").then((module) => module.openSettings(panel)), panel);
  await snap("settings-" + panel, 1500);
  if (panel === "about") continue;
  await page.evaluate(() => document.querySelectorAll("#settings-dialog details.advanced-section").forEach((item) => (item.open = true)));
  await snap("settings-" + panel + "-advanced", 300);
  await page.evaluate(() => document.querySelectorAll("#settings-dialog details.advanced-section").forEach((item) => (item.open = false)));
}
await page.evaluate(() => document.querySelectorAll("dialog[open]").forEach((dialog) => dialog.close()));

await page.evaluate(() => import("./activity.js").then((module) => module.openDrawer()));
await snap("events", 500);
await page.evaluate(() => import("./activity.js").then((module) => module.closeDrawer()));
await page.evaluate(() => import("./library.js").then((module) => module.showGrid()));

if (errors.length) console.log("Page errors:\n" + [...new Set(errors)].join("\n"));
console.log(notes.length ? "Findings:\n" + notes.join("\n") : "No layout findings.");
process.exit(0);
