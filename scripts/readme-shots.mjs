// README screenshots: `npm run readme-shots` (well-known games with their official Steam library art) or
// `npm run readme-shots -- --sample` (invented games with the landscapes Fit draws itself).
// Only the art is real: it is downloaded once from Steam's public CDN into a temp cache outside the repo.
// The account, paths, collections and Deck are always sample data. It never reads the real app, its data
// folder or real-app shots.
import http from "node:http";
import os from "node:os";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const ui = path.join(repo, "ui");
const media = path.join(repo, "docs/media");
const frames = process.argv.includes("--frames") ? fs.mkdtempSync(path.join(os.tmpdir(), "fit-copy-")) : null;
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".jpg": "image/jpeg" };
const sample = process.argv.includes("--sample");
const cache = path.join(os.tmpdir(), "fit-readme-art");
const CDN = "https://cdn.cloudflare.steamstatic.com/steam/apps/";
const REAL = [[620, "Portal 2"], [1145360, "Hades"], [413150, "Stardew Valley"], [367520, "Hollow Knight"], [1086940, "Baldur's Gate 3"], [292030, "The Witcher 3: Wild Hunt"], [1091500, "Cyberpunk 2077"], [105600, "Terraria"], [504230, "Celeste"], [646570, "Slay the Spire"], [1245620, "ELDEN RING"], [814380, "Sekiro: Shadows Die Twice"], [252950, "Rocket League"], [268910, "Cuphead"], [588650, "Dead Cells"], [1794680, "Vampire Survivors"]];
if (!sample) {
  fs.mkdirSync(cache, { recursive: true });
  const files = REAL.map(([id]) => [id, "library_600x900", id + ".jpg"]);
  files.push([REAL[1][0], "library_hero", "banner.jpg"]);
  for (const [id, asset, name] of files) {
    const target = path.join(cache, name);
    if (fs.existsSync(target)) continue;
    const reply = await fetch(CDN + id + "/" + asset + ".jpg");
    if (!reply.ok) throw new Error(`Steam CDN answered ${reply.status} for app ${id}. Try --sample.`);
    fs.writeFileSync(target, Buffer.from(await reply.arrayBuffer()));
  }
}
const server = http.createServer((request, response) => {
  const route = decodeURIComponent(new URL(request.url, "http://x").pathname);
  const art = !sample && route.match(/^\/art\/(\d+|banner)\.jpg$/);
  const file = art ? path.join(cache, art[1] + ".jpg") : path.join(ui, route);
  if (!(art || file.startsWith(ui + path.sep)) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) return void response.writeHead(404).end();
  response.writeHead(200, { "content-type": types[path.extname(file)] || "application/octet-stream" }).end(fs.readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const base = `http://127.0.0.1:${server.address().port}/index.html`;

const now = Math.floor(Date.now() / 1000);
const names = ["Aurora Drift", "Brass Lantern", "Cinder Vale", "Deepwater Signal", "Ember Circuit", "Frostline", "Glasshouse", "Harbor Lights", "Ironleaf", "Juniper Run", "Kestrel Wing", "Lowtide", "Moss & Marrow", "Nightjar", "Orbital Picnic", "Paper Comets"];
const folder = (name) => `D:\\Games\\${name}\\${name.replace(/\W+/g, "")}.exe`;
const titles = sample ? names : REAL.map(([, name]) => name);
const games = titles.map((name, index) => index % 3 === 0
  ? { name, app_id: 4000 + index, vibepollo: "synced", deck: true }
  : { name, shortcut_id: 100 + index, target: folder(name), vibepollo: index % 4 ? "synced" : "added", deck: index % 5 !== 0, ...(index === 7 ? { cover_issue: "Vibepollo has no cover" } : {}) })
  .map((game, index) => (sample ? game : { ...game, cover: `/art/${REAL[index][0]}.jpg` }));
const key = (game) => (game.app_id ? `app:${game.app_id}` : game.target);
function collection(id, name, indices) {
  const members = indices.map((i) => key(games[i]));
  return { id: "fit-c-" + id, name, games: members, members, syncPc: false, syncDeck: true };
}
const log = [
  { kind: "deck", message: "Steam Deck sync finished · 3 added, 1 updated", time: now - 240, detail: "" },
  { kind: "vibepollo-added", game: key(games[4]), message: "Added to Vibepollo", time: now - 900, detail: "" },
  { kind: "steam-added", game: key(games[4]), message: "Added to Steam", time: now - 960, detail: "" },
  { kind: "steam-added", game: key(games[10]), message: "Added to Steam", time: now - 7200, detail: "" },
];
const run = {
  id: 1, kind: "sync", target: "deck@steamdeck.local", started: now - 40, outcome: "running",
  steps: [
    { id: "connect", title: "Connecting", status: "done", durationMs: 640, summary: "deck@steamdeck.local", details: [] },
    { id: "read", title: "Reading the Deck's Steam state", status: "done", durationMs: 1200, summary: "16 shortcuts", details: [] },
    { id: "plan", title: "Planning", status: "done", durationMs: 20, summary: "3 to add, 1 to update", details: [] },
    { id: "artwork", title: "Uploading artwork", status: "running", summary: "", details: [], done: 9, total: 16, bytes: 2_100_000 },
    { id: "shortcuts", title: "Writing shortcuts.vdf", status: "pending", summary: "", details: [] },
  ],
};
const replies = {
  library_snapshot: { seq: 1, busy: false, waiting: false, outcome: 0, progress: null, prompt: null, deckOnline: true, games, log },
  settings_get: { gamesFolder: "D:\\Games", coverSize: 150, showBadges: true, deckEnabled: true, sort: "name", deckExcludedGames: [], deckHost: "steamdeck.local", deckUser: "deck", windowTimeout: 90, settleSeconds: 5, closeGrace: 8, collectionOrder: "local-first", historyLength: 200, maxCoverKb: 1024 },
  collections_view: { collections: [
    collection("couch", "Couch co-op", [13, 0, 2, 4, 12]),
    collection("short", "Short sessions", [1, 14, 8, 15, 9]),
  ] },
  library_hero_art: null,
  deck_copy_send: null,
  settings_integrations: { steam: { path: "C:\\Program Files (x86)\\Steam", account: "player", running: true, shortcuts: "" }, vibepolloUrl: "https://localhost:47990", vibepolloUser: "admin", sgdbKey: true },
  deck_exclusions: [], deck_exclude: [], deck_last_run: run, deck_watch_runs: null, update_check: null, library_job: null, library_bulk_job: null,
  deck_sign_in: { auth: "key", hasPassword: false, hasKey: true },
  clients_list: [{ uuid: "a", name: "Steam Deck", connected: true, lastSeen: (now - 60) * 1000, perm: 117440512, displayMode: "1280x800x60", allowClientCommands: true }],
  uninstall_preview: { game: titles[2], total: 6_420_000_000, items: [{ label: "Game folder", bytes: 6_400_000_000, path: "D:\\Games\\" + titles[2] }, { label: "Steam Deck shortcut and artwork", note: "Removed now if the Deck is reachable, otherwise on the next Deck sync." }], leftovers: [{ label: "Saved games", bytes: 20_000_000, path: "C:\\Users\\Player\\Saved Games\\" + titles[2], save: true }] },
};
const mock = `window.__TAURI__ = {
  core: { invoke: (command, args) => { const replies = (window.__replies ||= ${JSON.stringify(replies)});
    if (command === "library_hero_art" && !${sample} && args.id === ${games[1].shortcut_id}) return Promise.resolve({ banner: "/art/banner.jpg" });
    return command in replies ? Promise.resolve(replies[command]) : new Promise(() => {}); }, Channel: class { onmessage() {} } },
  event: { listen: async (name, callback) => { (window.__fitEvents ||= {})[name] = callback; return () => {}; } },
  app: { getVersion: async () => "1.0.0" },
  window: { getCurrentWindow: () => new Proxy({}, { get: () => async () => {} }) },
};`;

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1140, height: 740 }, deviceScaleFactor: 1.25, colorScheme: "dark", reducedMotion: "reduce" });
page.setDefaultTimeout(6000);
await page.addInitScript(mock);
const home = async () => {
  await page.goto(base);
  await page.waitForSelector("#shelves .tile");
  await page.mouse.move(0, 0);
  if (!sample) await page.evaluate(() => Promise.all(Array.from(document.querySelectorAll(".art img"), img => {
    img.loading = "eager";
    return img.decode();
  })));
};
const settle = async () => {
  await page.mouse.move(0, 0);
  await page.waitForTimeout(180);
};
const shot = async (name, scale = "css") => {
  await settle();
  await page.screenshot({ path: path.join(media, name + ".png"), scale });
};

try {
  await page.setViewportSize({ width: 1140, height: 690 });
  await home();
  await shot("hero", "device");
  await page.emulateMedia({ colorScheme: "light" });
  await shot("features/library", "device");
  await page.setViewportSize({ width: 1140, height: 740 });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.locator("#shelves .tile").filter({ hasText: titles[1] }).first().click();
  if (!sample) await page.waitForSelector('#hero-image[src="/art/banner.jpg"]:visible');
  await shot("features/streaming");
  if (frames) await recordTransfer();

  await home();
  await page.evaluate(() => import("./deck-run.js").then((module) => module.openLastRun()));
  await shot("features/deck");
  await home();
  await page.evaluate(() => import("./fix-all.js").then((module) => module.openFixAll()));
  await shot("features/fix-all");
  await home();
  await page.setViewportSize({ width: 1140, height: 485 });
  await page.locator("#game-index .nav-row", { hasText: "Couch co-op" }).click();
  await shot("features/collections");
  await page.setViewportSize({ width: 1140, height: 740 });
  await home();
  await page.keyboard.press("Control+k");
  await page.keyboard.type("deck");
  await shot("features/palette");
  await page.keyboard.press("Escape");
  await page.evaluate((game) => import("./uninstall.js").then((module) => module.openUninstall(game)), games[2]);
  await shot("features/uninstall");
  await home();
  await page.click("#open-events");
  await shot("features/live");
  console.log("README screenshots written to " + media);
  if (frames) console.log("Frames " + frames);
} finally {
  await browser.close();
  server.close();
}

// Record only the transfer controls. No game files or network devices are involved.
async function recordTransfer() {
  const box = page.locator("#deck-copy");
  const { x, y, width } = await box.boundingBox();
  const clip = { x: Math.floor(x) - 12, y: Math.floor(y) - 6, width: Math.ceil(width) + 24, height: 104 };
  const total = 12 * 1024 ** 3;
  let seq = 1;
  async function frame(state, done, delay) {
    if (state) {
      const deck_copy = { state, done, pending: total, total, free: 48 * 1024 ** 3, note: "" };
      const game = { ...games[1], deck_copy };
      await page.evaluate((payload) => window.__fitEvents["fit://delta"]({ payload }), { seq: ++seq, upsert: [game] });
      await page.waitForFunction((label) => document.querySelector("#deck-copy strong").textContent.includes(label),
        state === "synced" ? "up to date" : done === total ? "Checking" : Math.floor(100 * done / total) + "%");
    }
    await page.screenshot({ clip, scale: "css", path: path.join(frames, String(seq).padStart(3, "0") + "-" + delay + ".png") });
  }
  await frame(null, 0, 130);
  await box.locator("button").click();
  await page.mouse.move(0, 0);
  for (let step = 1; step < 20; step++) await frame("copying", Math.round(total * step / 20), 11);
  await frame("copying", total, 70);
  await frame("synced", total, 200);
}
