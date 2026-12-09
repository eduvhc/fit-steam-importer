// README screenshots: `npm run readme-shots` (well-known games with their official Steam library art) or
// `npm run readme-shots -- --sample` (invented games with the tinted-letter covers Fit draws itself).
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
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".jpg": "image/jpeg" };
const sample = process.argv.includes("--sample");
const cache = path.join(os.tmpdir(), "fit-readme-art");
const CDN = "https://cdn.cloudflare.steamstatic.com/steam/apps/";
const REAL = [[620, "Portal 2"], [1145360, "Hades"], [413150, "Stardew Valley"], [367520, "Hollow Knight"], [1086940, "Baldur's Gate 3"], [292030, "The Witcher 3: Wild Hunt"], [1091500, "Cyberpunk 2077"], [105600, "Terraria"], [504230, "Celeste"], [646570, "Slay the Spire"], [1245620, "ELDEN RING"], [814380, "Sekiro: Shadows Die Twice"], [252950, "Rocket League"], [268910, "Cuphead"], [588650, "Dead Cells"], [1794680, "Vampire Survivors"]];
if (!sample) {
  fs.mkdirSync(cache, { recursive: true });
  for (const [id] of REAL) {
    const target = path.join(cache, id + ".jpg");
    if (fs.existsSync(target)) continue;
    const reply = await fetch(CDN + id + "/library_600x900.jpg");
    if (!reply.ok) throw new Error(`Steam CDN answered ${reply.status} for app ${id}; try --sample`);
    fs.writeFileSync(target, Buffer.from(await reply.arrayBuffer()));
  }
}
const server = http.createServer((request, response) => {
  const route = decodeURIComponent(new URL(request.url, "http://x").pathname);
  const art = route.match(/^\/art\/(\d+)\.jpg$/);
  const file = art ? path.join(cache, art[1] + ".jpg") : path.join(ui, route);
  if (!(art || file.startsWith(ui)) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) return void response.writeHead(404).end();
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
  settings_get: { gamesFolder: "D:\\Games", coverSize: 170, showBadges: true, deckEnabled: true, sort: "name", deckExcludedGames: [], deckHost: "steamdeck.local", deckUser: "deck", windowTimeout: 90, settleSeconds: 5, closeGrace: 8, collectionOrder: "local-first", historyLength: 200, maxCoverKb: 1024 },
  collections_view: { collections: [
    { id: "fit-c-couch", name: "Couch co-op", games: [key(games[1]), key(games[5]), key(games[9])], members: [key(games[1]), key(games[5]), key(games[9])], syncPc: false, syncDeck: true },
    { id: "fit-c-short", name: "Short evenings", games: [key(games[2]), key(games[12])], members: [key(games[2]), key(games[12])], syncPc: false, syncDeck: true },
  ] },
  settings_integrations: { steam: { path: "C:\\Program Files (x86)\\Steam", account: "player", running: true, shortcuts: "" }, vibepolloUrl: "https://localhost:47990", vibepolloUser: "admin", sgdbKey: true },
  deck_exclusions: [], deck_exclude: [], deck_last_run: run, deck_watch_runs: null, update_check: null, library_job: null, library_bulk_job: null,
  deck_sign_in: { auth: "key", hasPassword: false, hasKey: true },
  clients_list: [{ uuid: "a", name: "Steam Deck", connected: true, lastSeen: (now - 60) * 1000, perm: 117440512, displayMode: "1280x800x60", allowClientCommands: true }],
  uninstall_preview: { game: titles[6], total: 6_420_000_000, items: [{ label: "Game folder", bytes: 6_400_000_000, path: "D:\\Games\\" + titles[6] }, { label: "Steam Deck shortcut and artwork", note: "Removed now if the Deck is reachable, otherwise on the next Deck sync." }], leftovers: [{ label: "Saved games", bytes: 20_000_000, path: "C:\\Users\\Player\\Saved Games\\" + titles[6], save: true }] },
};
const mock = `window.__TAURI__ = {
  core: { invoke: (command, args) => { const replies = (window.__replies ||= ${JSON.stringify(replies)});
    return command in replies ? Promise.resolve(replies[command]) : new Promise(() => {}); }, Channel: class { onmessage() {} } },
  event: { listen: async () => () => {} },
  app: { getVersion: async () => "1.0.0" },
  window: { getCurrentWindow: () => new Proxy({}, { get: () => async () => {} }) },
};`;

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
await page.addInitScript(mock);
await page.emulateMedia({ reducedMotion: "reduce" });
await page.goto(base);
await page.waitForSelector("#shelves .tile");
await page.waitForFunction(() => [...document.images].every((image) => image.complete));
const settle = () => page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove())).then(() => page.waitForTimeout(300));
const shot = async (name) => { await settle(); await page.screenshot({ path: path.join(media, "features", name + ".png"), scale: "css" }); };
const home = () => page.evaluate(() => import("./library.js").then((module) => module.showGrid()));

// The hero: the library at 2x, framed on a quiet gradient.
await settle();
const app = (await page.screenshot()).toString("base64");
const frame = await browser.newPage({ viewport: { width: 1440, height: 950 }, deviceScaleFactor: 2 });
await frame.setContent(`<body style="margin:0;height:100vh;display:grid;place-items:center;background:radial-gradient(120% 90% at 10% 0%,#243a5e,#0f141b 70%)"><img src="data:image/png;base64,${app}" style="width:1280px;border-radius:12px;box-shadow:0 30px 80px #000a,0 0 0 1px #ffffff1a"></body>`);
await frame.screenshot({ path: path.join(media, "hero.png") });

await shot("library");
await page.locator("#shelves .tile").nth(7).click();
await shot("streaming");
await home();
await page.evaluate(() => import("./deck-run.js").then((module) => module.openLastRun()));
await shot("deck");
await page.evaluate(() => document.getElementById("deck-run-dialog")?.close());
await page.evaluate(() => import("./fix-all.js").then((module) => module.openFixAll()));
await shot("fix-all");
await page.evaluate(() => document.getElementById("fix-all-dialog")?.close());
await page.locator("#game-index *", { hasText: "Couch co-op" }).last().click();
await page.locator("#shelves .tile").first().hover();
await shot("collections");
await home();
await page.mouse.move(0, 0);
await page.keyboard.press("Control+k");
await page.keyboard.type("deck");
await shot("palette");
await page.keyboard.press("Escape");
await page.evaluate((game) => import("./uninstall.js").then((module) => module.openUninstall(game)), games[6]);
await shot("uninstall");
await page.evaluate(() => document.getElementById("uninstall-dialog")?.close());
await page.click("#open-events");
await shot("live");

await browser.close();
server.close();
console.log("README screenshots written to " + media);
