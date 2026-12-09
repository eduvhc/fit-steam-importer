import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "../ui");
const media = path.resolve(here, "../docs/media");
const coversDir = process.env.FIT_DEMO_COVERS || "D:\\Games\\_covers";
const work = fs.mkdtempSync(path.join(process.env.TEMP || "/tmp", "fit-demo-"));
fs.mkdirSync(media, { recursive: true });

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".jpg": "image/jpeg", ".svg": "image/svg+xml", ".wasm": "application/wasm", ".webm": "video/webm" };
const server = http.createServer((request, response) => {
  const url = decodeURIComponent(new URL(request.url, "http://x").pathname);
  const [base, rel] = url.startsWith("/covers/") ? [coversDir, url.slice(8)] : url.startsWith("/work/") ? [work, url.slice(6)] : [root, url];
  const file = path.join(base, rel);
  if (!file.startsWith(base) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) return response.writeHead(404).end();
  response.writeHead(200, { "content-type": types[path.extname(file).toLowerCase()] || "application/octet-stream" }).end(fs.readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = "http://127.0.0.1:" + server.address().port;

const cover = (file) => (fs.existsSync(path.join(coversDir, file)) ? origin + "/covers/" + encodeURIComponent(file) : undefined);
const now = Math.floor(Date.now() / 1000);
const games = [
  { name: "Assassin's Creed Black Flag Resynced", shortcut_id: 11, target: "D:\\Games\\AC Black Flag\\AC4BFSP.exe", vibepollo: "added", deck: true, cover: cover("AC Black Flag Resynced.png") },
  { name: "Battlefield 6", app_id: 2807960, vibepollo: "synced", deck: true, cover: cover("steam_2807960.png") },
  { name: "Grand Theft Auto III – The Definitive Edition", shortcut_id: 12, target: "D:\\Games\\GTA III\\Gameface\\Binaries\\Win64\\LibertyCity.exe", vibepollo: "added", deck: true, cover: cover("GTA III - Definitive Edition.png") },
  { name: "Grand Theft Auto IV: The Complete Edition", shortcut_id: 13, target: "D:\\Games\\GTA IV\\GTAIV.exe", vibepollo: "added", deck: false, cover: cover("Grand Theft Auto IV.png") },
  { name: "Grand Theft Auto: San Andreas – The Definitive Edition", shortcut_id: 14, target: "D:\\Games\\GTA SA\\Gameface\\Binaries\\Win64\\SanAndreas.exe", vibepollo: "added", deck: true, cover: cover("GTA San Andreas - Definitive Edition.png") },
  { name: "Grand Theft Auto: Vice City – The Definitive Edition", shortcut_id: 15, target: "D:\\Games\\GTA VC\\Gameface\\Binaries\\Win64\\ViceCity.exe", vibepollo: "added", deck: true, cover: cover("GTA Vice City - Definitive Edition.png") },
  { name: "Hades", shortcut_id: 7, target: "D:\\Games\\Hades\\Hades.exe", vibepollo: "added", deck: true, cover: cover("Hades.png") },
  { name: "METAL GEAR SOLID Δ: SNAKE EATER", shortcut_id: 16, target: "D:\\Games\\MGS Delta\\MGSDelta.exe", vibepollo: null, deck: false, cover: cover("METAL GEAR SOLID DELTA.png") },
  { name: "Stellar Blade", shortcut_id: 17, target: "D:\\Games\\Stellar Blade\\SB.exe", vibepollo: "added", deck: true, cover_issue: "Vibepollo shows a placeholder", cover: cover("Stellar Blade.png") },
];
const log = [
  { kind: "deck", message: "Steam Deck sync finished · 2 added, 1 updated, 0 removed", time: now - 300, detail: "Shortcuts written" },
  { kind: "vibepollo-added", game: "D:\\Games\\Hades\\Hades.exe", message: "Added to Vibepollo", time: now - 900, detail: "" },
  { kind: "steam-added", game: "D:\\Games\\Hades\\Hades.exe", message: "Added to Steam", time: now - 960, detail: "" },
  { kind: "error", message: "Vibepollo did not answer: connection refused", time: now - 5400, detail: "connect ECONNREFUSED 127.0.0.1:47990" },
];
const run = {
  id: 4, kind: "sync", target: "deck@steamdeck", started: now - 300, outcome: "ok",
  steps: [
    { id: "connect", title: "Connecting", status: "done", durationMs: 640, summary: "deck@steamdeck", details: [] },
    { id: "read", title: "Reading the Deck's Steam state", status: "done", durationMs: 1200, summary: "24 shortcuts", details: [] },
    { id: "plan", title: "Planning", status: "done", durationMs: 30, summary: "2 to add, 1 to update", details: ["Add: Hades", "Add: Stellar Blade", "Update: Battlefield 6"] },
    { id: "artwork", title: "Uploading artwork", status: "done", durationMs: 5400, summary: "12 images", details: [], done: 12, total: 12, bytes: 6_800_000 },
    { id: "shortcuts", title: "Writing shortcuts.vdf", status: "done", durationMs: 310, summary: "3 changes", details: [] },
  ],
};
const replies = {
  snapshot: { seq: 1, busy: false, waiting: false, outcome: 0, progress: null, prompt: null, deck_online: true, games, log },
  bulk_job: null,
  inspect_drop: { kind: "dir", folder: "D:\\Games", exe: null, inside: false },
  deck_exclude: [],
  undo_removal: null,
  get_settings: { gamesFolder: "D:\\Games", coverSize: 190, showBadges: true, deckEnabled: true, scanOnStart: true, deckAutoSync: true, restartIdleSteam: true, sort: "name", deckExcludedGames: [], deckHost: "steamdeck", deckUser: "deck", windowTimeout: 90, settleSeconds: 5, closeGrace: 8, collectionOrder: "local-first", historyLength: 200, maxCoverKb: 1024 },
  collections_view: { collections: [{ id: "fit-c-open-world-1", name: "Open world", games: ["D:\\Games\\GTA VC\\Gameface\\Binaries\\Win64\\ViceCity.exe", "D:\\Games\\GTA SA\\Gameface\\Binaries\\Win64\\SanAndreas.exe", "D:\\Games\\AC Black Flag\\AC4BFSP.exe"], syncPc: false, syncDeck: true, members: ["D:\\Games\\GTA VC\\Gameface\\Binaries\\Win64\\ViceCity.exe", "D:\\Games\\GTA SA\\Gameface\\Binaries\\Win64\\SanAndreas.exe", "D:\\Games\\AC Black Flag\\AC4BFSP.exe"] }] },
  integrations: { steam: { path: "C:\\Program Files (x86)\\Steam", account: "player", running: true, shortcuts: "C:\\Program Files (x86)\\Steam\\userdata\\12345678\\config\\shortcuts.vdf" }, vibepolloUrl: "https://localhost:47990", vibepolloUser: "admin", sgdbKey: true },
  deck_exclusions: [],
  clients_list: [{ uuid: "a", name: "Steam Deck", connected: true, lastSeen: (now - 60) * 1000, perm: 117440512, displayMode: "1280x800x60", allowClientCommands: true }],
  deck_last_run: run,
  uninstall_preview: { game: "Hades", total: 15_420_000_000, items: [{ label: "Game folder", bytes: 15_400_000_000, path: "D:\\Games\\Hades" }, { label: "Streaming app and cover", bytes: 420_000 }, { label: "Steam shortcut and artwork", bytes: 19_000_000 }, { label: "Steam Deck shortcut and artwork", note: "Removed now if the Deck is reachable, otherwise on the next Deck sync." }], leftovers: [{ label: "Saved games", bytes: 2_000_000, path: "C:\\Users\\Player\\Saved Games\\Hades", save: true }] },
};
const mock = `window.__TAURI__ = {
  core: { invoke: (command, args) => { const replies = ${JSON.stringify(replies)};
    if (["fix_game_cover", "deck_sync"].includes(command) || (command === "bulk_job" && args && args.keys)) return new Promise((done) => setTimeout(() => done(null), 500));
    return command in replies ? Promise.resolve(replies[command]) : new Promise(() => {}); } },
  event: { listen: async (name, callback) => { (window.__fitEvents ||= {})[name] = callback; return () => {}; } },
  app: { getVersion: async () => "1.0.0" },
  window: { getCurrentWindow: () => new Proxy({}, { get: () => async () => {} }) },
};`;

const overlay = () => {
  const cursor = document.createElement("div");
  Object.assign(cursor.style, { position: "fixed", left: "0", top: "0", width: "22px", height: "22px", marginLeft: "-11px", marginTop: "-11px", borderRadius: "50%", background: "rgba(255,255,255,.85)", boxShadow: "0 0 0 3px rgba(80,140,255,.55), 0 4px 14px rgba(0,0,0,.5)", zIndex: "2147483647", pointerEvents: "none", transition: "transform .12s", transform: "translate(-100px,-100px)" });
  const caption = document.createElement("div");
  Object.assign(caption.style, { position: "fixed", left: "50%", bottom: "56px", transform: "translateX(-50%)", padding: "18px 36px", borderRadius: "16px", background: "rgba(8,12,22,.82)", color: "#fff", font: "600 34px/1.2 'Segoe UI', system-ui, sans-serif", letterSpacing: ".2px", boxShadow: "0 12px 40px rgba(0,0,0,.45)", zIndex: "2147483646", pointerEvents: "none", opacity: "0", transition: "opacity .45s", whiteSpace: "nowrap", backdropFilter: "blur(8px)" });
  const mount = () => document.body.append(cursor, caption);
  document.body ? mount() : addEventListener("DOMContentLoaded", mount);
  addEventListener("mousemove", (event) => (cursor.style.transform = `translate(${event.clientX}px,${event.clientY}px)`), true);
  addEventListener("mousedown", () => (cursor.style.scale = "0.75"), true);
  addEventListener("mouseup", () => (cursor.style.scale = "1"), true);
  window.__caption = (text) => {
    caption.style.opacity = "0";
    if (text) setTimeout(() => { caption.textContent = text; caption.style.opacity = "1"; }, text && caption.textContent ? 350 : 0);
  };
};

const browser = await chromium.launch();
const at = { x: 960, y: 540 };
async function glide(page, x, y, ms = 700) {
  const steps = Math.max(8, Math.round(ms / 16));
  const from = { ...at };
  for (let index = 1; index <= steps; index++) {
    const t = index / steps;
    const ease = t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2;
    await page.mouse.move(from.x + (x - from.x) * ease, from.y + (y - from.y) * ease);
    await page.waitForTimeout(ms / steps);
  }
  Object.assign(at, { x, y });
}
async function glideTo(page, locator, ms) {
  const box = await locator.boundingBox();
  await glide(page, box.x + box.width / 2, box.y + box.height / 2, ms);
}
const caption = (page, text) => page.evaluate((value) => window.__caption(value), text);
const closeDialogs = (page) => page.evaluate(() => document.querySelectorAll("dialog[open]").forEach((dialog) => dialog.close()));

async function open(context, tour = true) {
  const page = await context.newPage();
  await page.addInitScript(mock);
  if (tour) await page.addInitScript(overlay);
  await page.goto(origin + "/index.html");
  await page.waitForSelector("#shelves .tile");
  await page.waitForFunction(() => [...document.images].every((image) => image.complete));
  await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
  await page.waitForTimeout(800);
  return page;
}

const video = { width: 1920, height: 1080 };
const context = await browser.newContext({ viewport: video, recordVideo: { dir: work, size: video } });
const recordingStarted = Date.now();
const page = await open(context);
const lead = (Date.now() - recordingStarted) / 1000 + 0.3;
await caption(page, "Your games. On Steam, streaming and the Deck.");
await page.waitForTimeout(2600);
const hades = page.locator("#shelves .tile").filter({ hasText: "Hades" }).first();
await glideTo(page, page.locator("#shelves .tile").nth(1), 900);
await page.waitForTimeout(600);
await glideTo(page, hades, 900);
await page.waitForTimeout(1400);
await caption(page, "One click: where every game is available");
await hades.click();
await page.waitForTimeout(800);
await glide(page, 900, 820, 900);
await page.waitForTimeout(2600);

await caption(page, "Fix all: covers, streaming and the Deck, step by step");
await glideTo(page, page.locator("#back-to-grid"), 700);
await page.locator("#back-to-grid").click();
await page.waitForTimeout(600);
await glideTo(page, page.locator("#fix-all"), 900);
await page.locator("#fix-all").click();
await page.waitForTimeout(6200);
await closeDialogs(page);

await caption(page, "Ctrl+K finds any game, action or setting");
await glide(page, 960, 300, 600);
await page.keyboard.press("Control+k");
await page.waitForTimeout(500);
await page.keyboard.type("stellar", { delay: 140 });
await page.waitForTimeout(1800);
await page.keyboard.press("Escape");

await caption(page, "Steam Deck sync you can watch, step by step");
await page.evaluate(() => { import("./deck-run.js").then((module) => module.openLastRun()); });
await page.waitForTimeout(3600);
await closeDialogs(page);

await caption(page, "Settings that start with what matters");
await glideTo(page, page.locator("#open-settings, .title-icon:not(.events-button)").last(), 800);
await page.evaluate(() => { import("./settings.js").then((module) => module.openSettings("overview")); });
await page.waitForTimeout(3400);
await closeDialogs(page);

await caption(page, "Recent activity, problems first");
await glideTo(page, page.locator("#open-events"), 800);
await page.locator("#open-events").click();
await page.waitForTimeout(3200);
await caption(page, "Fit Steam Importer");
await page.waitForTimeout(2600);
const recorded = await page.video().path();
await context.close();

const shotContext = await browser.newContext({ viewport: { width: 1600, height: 1000 } });
const shot = await open(shotContext, false);
await shot.mouse.move(-50, -50);
const snap = async (name, settle = 500) => {
  await shot.waitForTimeout(settle);
  await shot.screenshot({ path: path.join(media, name + ".png") });
};
await snap("library");
await shot.locator("#shelves .tile").filter({ hasText: "Hades" }).first().click();
await shot.mouse.move(-50, -50);
await snap("game");
await shot.evaluate(() => import("./library.js").then((module) => module.showGrid()));
await shot.locator("#fix-all").click();
await snap("fix-all", 4500);
await closeDialogs(shot);
await shot.evaluate(() => { import("./deck-run.js").then((module) => module.openLastRun()); });
await snap("deck-sync");
await closeDialogs(shot);
await shot.evaluate(() => { import("./settings.js").then((module) => module.openSettings("overview")); });
await snap("settings");
await closeDialogs(shot);
await shot.keyboard.press("Control+k");
await shot.keyboard.type("gta", { delay: 30 });
await snap("palette");
await shot.keyboard.press("Escape");
await shot.locator("#open-events").click();
await snap("events");
await shotContext.close();

const features = path.join(media, "features");
fs.mkdirSync(features, { recursive: true });
const sharp = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
const raw = await open(sharp, false);
await raw.mouse.move(-50, -50);
const rawShot = async (name, settle = 500) => {
  await raw.waitForTimeout(settle);
  await raw.screenshot({ path: path.join(work, name + ".png") });
};
const reset = async () => {
  await raw.keyboard.press("Escape");
  await closeDialogs(raw);
  await raw.evaluate(() => import("./library.js").then((module) => module.showGrid()));
  await raw.mouse.move(-50, -50);
  await raw.waitForTimeout(200);
  await raw.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
};
await rawShot("hero");
await rawShot("library");
await raw.locator("#shelves .tile").filter({ hasText: "Hades" }).first().click();
await raw.mouse.move(-50, -50);
await rawShot("streaming");
await reset();
await raw.locator("#fix-all").click();
await rawShot("fix-all", 4500);
await reset();
await raw.evaluate(() => { import("./deck-run.js").then((module) => module.openLastRun()); });
await rawShot("deck");
await reset();
const navRow = (name) => raw.locator("#game-index .nav-row", { hasText: name }).first();
await raw.waitForTimeout(5500);
await raw.evaluate(() => { document.querySelectorAll(".toast").forEach((item) => item.remove()); getSelection().removeAllRanges(); });
const draggedTile = raw.locator("#shelves .tile").filter({ hasText: "Battlefield 6" }).first();
await draggedTile.scrollIntoViewIfNeeded();
const dragged = await draggedTile.boundingBox();
const target = await navRow("Open world").boundingBox();
await raw.mouse.move(dragged.x + dragged.width / 2, dragged.y + dragged.height / 2);
await raw.mouse.down();
await raw.mouse.move(dragged.x + dragged.width / 2 + 12, dragged.y + dragged.height / 2 + 12, { steps: 4 });
await raw.mouse.move(target.x + 40, target.y + target.height / 2, { steps: 12 });
await raw.mouse.move(target.x + 44, target.y + target.height / 2, { steps: 2 });
await rawShot("collections", 150);
await raw.keyboard.press("Escape");
await raw.mouse.move(5, 890);
await raw.mouse.up();
await reset();
await raw.keyboard.press("Control+k");
await raw.keyboard.type("gta", { delay: 30 });
await rawShot("palette");
await reset();
await raw.evaluate(() => import("./uninstall.js").then((module) => module.openUninstall({ name: "Hades", shortcut_id: 7, target: "D:\\Games\\Hades\\Hades.exe" })));
await rawShot("uninstall", 600);
await reset();
await raw.locator("#open-events").click();
await rawShot("live");
await sharp.close();

const framer = await browser.newContext({ viewport: { width: 1600, height: 1060 }, deviceScaleFactor: 2 });
const framePage = await framer.newPage();
const frame = async (name, out, scale = 1) => {
  const data = "data:image/png;base64," + fs.readFileSync(path.join(work, name + ".png")).toString("base64");
  await framePage.setViewportSize({ width: 1600, height: 1060 });
  await framePage.setContent(`<!doctype html><style>
    html,body{margin:0}
    .stage{width:1600px;height:1060px;display:grid;place-items:center;background:radial-gradient(120% 90% at 15% 0%,#2a3c66 0%,rgba(42,60,102,0) 60%),radial-gradient(90% 80% at 100% 100%,#1d4f6e 0%,rgba(29,79,110,0) 55%),linear-gradient(160deg,#111827,#0b1220)}
    img{width:1440px;height:900px;border-radius:14px;box-shadow:0 30px 80px rgba(0,0,0,.55),0 0 0 1px rgba(255,255,255,.08)}
  </style><div class="stage"><img src="${data}"></div>`);
  await framePage.waitForFunction(() => document.images[0].complete);
  await framePage.screenshot({ path: out, scale: scale === 1 ? "device" : "css" });
};
await frame("hero", path.join(media, "hero.png"));
for (const name of ["library", "streaming", "deck", "fix-all", "collections", "palette", "uninstall", "live"]) await frame(name, path.join(features, name + ".png"), 0.5);
await framer.close();

const webm = path.join(work, "demo.webm");
fs.renameSync(recorded, webm);
const convert = await browser.newContext({ viewport: { width: 400, height: 300 } });
const encoder = await convert.newPage();
await encoder.goto(origin + "/index.html");
const mp4 = await encoder.evaluate(async ({ source, lead }) => {
  const player = document.createElement("video");
  player.muted = true;
  player.src = source;
  await new Promise((done) => (player.oncanplaythrough = done));
  const recorder = new MediaRecorder(player.captureStream(30), { mimeType: "video/mp4;codecs=avc1.640028", videoBitsPerSecond: 1_600_000 });
  const parts = [];
  recorder.ondataavailable = (event) => parts.push(event.data);
  const stopped = new Promise((done) => (recorder.onstop = done));
  await player.play();
  await new Promise((done) => { const wait = () => (player.currentTime >= lead ? done() : requestAnimationFrame(wait)); wait(); });
  recorder.start(1000);
  await new Promise((done) => (player.onended = done));
  recorder.stop();
  await stopped;
  const bytes = new Uint8Array(await new Blob(parts).arrayBuffer());
  let text = "";
  for (let index = 0; index < bytes.length; index += 32768) text += String.fromCharCode(...bytes.subarray(index, index + 32768));
  return btoa(text);
}, { source: origin + "/work/demo.webm", lead });
fs.writeFileSync(path.join(media, "demo.mp4"), Buffer.from(mp4, "base64"));

const gif = await encoder.evaluate(async ({ source, width, fps, lead }) => {
  let player = document.createElement("video");
  player.muted = true;
  player.src = source;
  await new Promise((done) => (player.onloadeddata = done));
  const height = Math.round((player.videoHeight * width) / player.videoWidth / 2) * 2;
  const canvas = new OffscreenCanvas(width, height);
  const context = canvas.getContext("2d", { willReadFrequently: true });
  const pass = async (each) => {
    player = document.createElement("video");
    player.muted = true;
    player.src = source;
    await new Promise((done) => (player.onloadeddata = done));
    let next = lead;
    await new Promise((finished) => {
      const tick = (_, meta) => {
        if (meta.mediaTime >= next) {
          next += 1 / fps;
          context.drawImage(player, 0, 0, width, height);
          each(context.getImageData(0, 0, width, height).data);
        }
        if (!player.ended) player.requestVideoFrameCallback(tick);
      };
      player.onended = finished;
      player.requestVideoFrameCallback(tick);
      player.play();
    });
  };
  const counts = new Map();
  await pass((data) => {
    for (let index = 0; index < data.length; index += 4 * 7) {
      const key = ((data[index] >> 3) << 10) | ((data[index + 1] >> 3) << 5) | (data[index + 2] >> 3);
      counts.set(key, (counts.get(key) || 0) + 1);
    }
  });
  let boxes = [[...counts.entries()].map(([key, count]) => [((key >> 10) & 31) * 8 + 4, ((key >> 5) & 31) * 8 + 4, (key & 31) * 8 + 4, count])];
  while (boxes.length < 255) {
    let pick = -1, best = 0, channel = 0;
    boxes.forEach((box, index) => {
      if (box.length < 2) return;
      for (let c = 0; c < 3; c++) {
        let low = 255, high = 0, weight = 0;
        for (const color of box) { low = Math.min(low, color[c]); high = Math.max(high, color[c]); weight += color[3]; }
        const score = (high - low) * Math.sqrt(weight);
        if (score > best) { best = score; pick = index; channel = c; }
      }
    });
    if (pick < 0) break;
    const box = boxes[pick].sort((a, b) => a[channel] - b[channel]);
    const total = box.reduce((sum, color) => sum + color[3], 0);
    let run = 0, split = 1;
    for (; split < box.length - 1; split++) { run += box[split - 1][3]; if (run >= total / 2) break; }
    boxes.splice(pick, 1, box.slice(0, split), box.slice(split));
  }
  const palette = boxes.map((box) => {
    const weight = box.reduce((sum, color) => sum + color[3], 0);
    return [0, 1, 2].map((c) => Math.round(box.reduce((sum, color) => sum + color[c] * color[3], 0) / weight));
  });
  const lookup = new Map();
  const nearest = (r, g, b) => {
    const key = ((r >> 2) << 12) | ((g >> 2) << 6) | (b >> 2);
    let found = lookup.get(key);
    if (found !== undefined) return found;
    let best = Infinity;
    palette.forEach(([pr, pg, pb], index) => {
      const distance = (pr - r) ** 2 * 2 + (pg - g) ** 2 * 4 + (pb - b) ** 2 * 3;
      if (distance < best) { best = distance; found = index; }
    });
    lookup.set(key, found);
    return found;
  };
  const clear = 255;
  const out = [];
  const bytes = (...values) => out.push(...values);
  const word = (value) => bytes(value & 255, value >> 8);
  for (const char of "GIF89a") bytes(char.charCodeAt(0));
  word(width); word(height); bytes(0xf7, 0, 0);
  for (let index = 0; index < 256; index++) bytes(...(palette[index] || [0, 0, 0]));
  bytes(0x21, 0xff, 11, ..."NETSCAPE2.0".split("").map((char) => char.charCodeAt(0)), 3, 1, 0, 0, 0);
  let previous = null;
  const delay = Math.round(100 / fps);
  const encodeFrame = (data) => {
    const indices = new Uint8Array(width * height);
    for (let pixel = 0; pixel < indices.length; pixel++) indices[pixel] = nearest(data[pixel * 4], data[pixel * 4 + 1], data[pixel * 4 + 2]);
    const same = (a, b) => a === b || (palette[a][0] - palette[b][0]) ** 2 + (palette[a][1] - palette[b][1]) ** 2 + (palette[a][2] - palette[b][2]) ** 2 < 400;
    if (previous) for (let pixel = 0; pixel < indices.length; pixel++) if (same(indices[pixel], previous[pixel])) indices[pixel] = previous[pixel];
    let left = 0, top = 0, right = width - 1, bottom = height - 1;
    if (previous) {
      left = width; top = height; right = -1; bottom = -1;
      for (let y = 0; y < height; y++)
        for (let x = 0; x < width; x++)
          if (indices[y * width + x] !== previous[y * width + x]) { left = Math.min(left, x); right = Math.max(right, x); top = Math.min(top, y); bottom = Math.max(bottom, y); }
      if (right < 0) { left = top = right = bottom = 0; }
    }
    const w = right - left + 1, h = bottom - top + 1;
    const region = new Uint8Array(w * h);
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) {
        const at = (top + y) * width + left + x;
        region[y * w + x] = previous && indices[at] === previous[at] ? clear : indices[at];
      }
    previous = indices;
    bytes(0x21, 0xf9, 4, 0x05, delay & 255, delay >> 8, clear, 0);
    bytes(0x2c); word(left); word(top); word(w); word(h); bytes(0);
    const minimum = 8;
    bytes(minimum);
    const codes = [];
    let size = minimum + 1, dictionary = new Map(), next = 258, bits = 0, buffer = 0;
    const emit = (code) => { buffer |= code << bits; bits += size; while (bits >= 8) { codes.push(buffer & 255); buffer >>= 8; bits -= 8; } };
    emit(256);
    let prefix = region[0];
    for (let index = 1; index < region.length; index++) {
      const value = region[index];
      const key = prefix * 256 + value;
      const known = dictionary.get(key);
      if (known !== undefined) { prefix = known; continue; }
      emit(prefix);
      if (next < 4096) { dictionary.set(key, next++); if (next > 1 << size && size < 12) size++; }
      else { emit(256); dictionary = new Map(); next = 258; size = minimum + 1; }
      prefix = value;
    }
    emit(prefix);
    emit(257);
    if (bits) codes.push(buffer & 255);
    for (let index = 0; index < codes.length; index += 255) { const chunk = codes.slice(index, index + 255); bytes(chunk.length, ...chunk); }
    bytes(0);
  };
  await pass(encodeFrame);
  bytes(0x3b);
  let text = "";
  for (let index = 0; index < out.length; index += 32768) text += String.fromCharCode(...out.slice(index, index + 32768));
  return btoa(text);
}, { source: origin + "/work/demo.webm", width: 960, fps: 6, lead });
fs.writeFileSync(path.join(media, "demo.gif"), Buffer.from(gif, "base64"));

await browser.close();
server.close();
fs.rmSync(work, { recursive: true, force: true });
for (const file of fs.readdirSync(media)) console.log(path.join(media, file), (fs.statSync(path.join(media, file)).size / 1048576).toFixed(2) + " MB");
