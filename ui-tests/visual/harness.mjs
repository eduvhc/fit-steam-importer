// Shared harness for the screenshot run: a static server for ui/, the mocked __TAURI__, fake data,
// the layout, hover and axe audits, and the problem list every screen adds to.
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

let chromium;
try {
  ({ chromium } = await import("playwright"));
} catch {
  console.log("Playwright is not installed; skipping screenshots.");
  process.exit(0);
}

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../ui");
const out = path.resolve(process.argv[2] || path.join(root, "../ui-tests/visual/out"));
fs.mkdirSync(out, { recursive: true });
for (const file of fs.readdirSync(out)) if (file.endsWith(".png")) fs.rmSync(path.join(out, file));

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml", ".wasm": "application/wasm" };
const server = http.createServer((request, response) => {
  const file = path.join(root, decodeURIComponent(new URL(request.url, "http://x").pathname));
  if (!file.startsWith(root) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
    response.writeHead(404).end();
    return;
  }
  response.writeHead(200, { "content-type": types[path.extname(file)] || "application/octet-stream" }).end(fs.readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const base = "http://127.0.0.1:" + server.address().port + "/index.html";

const now = Math.floor(Date.now() / 1000);
const long = "The Extraordinarily Long Named Adventure of the Endless Title That Never Stops: Definitive Director's Cut";
const games = [
  { name: "Portal 2", app_id: 620, vibepollo: "synced", deck: true },
  { name: "Hades", shortcut_id: 7, target: "D:\\Games\\Hades\\Hades.exe", vibepollo: "added", deck: false },
  { name: long, shortcut_id: 8, target: "D:\\Games\\Long\\" + long + "\\game.exe", vibepollo: "added", deck: true, cover_issue: "Vibepollo has no cover" },
  { name: "Odd Launcher", target: "", folder: "D:\\Games\\Odd", status: "Needs review", note: "Multiple likely launchers." },
  ...Array.from({ length: 14 }, (_, index) => ({ name: "Game " + (index + 1), app_id: 1000 + index, vibepollo: index % 2 ? "synced" : null })),
];
const log = [
  { kind: "steam-added", game: "D:\\Games\\Hades\\Hades.exe", message: "Added to Steam", time: now - 7200, detail: "" },
  { kind: "vibepollo-added", game: "app:620", message: "Added to Vibepollo", time: now - 600, detail: "" },
  { kind: "deck", message: "Steam Deck sync finished · 2 added, 1 updated, 0 removed with a fairly long summary line", time: now - 300, detail: "Shortcuts written" },
  { kind: "error", message: "Vibepollo did not answer: connection refused by the remote host at 127.0.0.1:47990", time: now - 90000, detail: "raw" },
];
const run = {
  id: 3, kind: "sync", target: "deck@steamdeck.local", started: now - 30, outcome: "failed",
  steps: [
    { id: "connect", title: "Connecting", status: "done", durationMs: 820, summary: "deck@steamdeck.local", details: [] },
    { id: "read", title: "Reading the Deck's Steam state", status: "done", durationMs: 1400, summary: "18 shortcuts", details: ["user 123456789"] },
    { id: "plan", title: "Planning", status: "done", durationMs: 30, summary: "1 to add", details: ["Add: " + long] },
    { id: "artwork", title: "Uploading artwork", status: "failed", durationMs: 9000, summary: "", details: [], done: 12, total: 59, bytes: 3_400_000, problem: { title: "Deck asleep or offline", hint: "Wake the Steam Deck.", raw: "ssh: connect to host steamdeck.local port 22: Connection timed out" } },
    { id: "shortcuts", title: "Writing shortcuts.vdf", status: "skipped", summary: "", details: [] },
  ],
};
const replies = {
  library_snapshot: { seq: 1, busy: false, waiting: false, outcome: 0, progress: null, prompt: null, deckOnline: true, games, log },
  library_bulk_job: null,
  deck_exclude: [],
  library_undo_removal: null,
  library_job: null,
  library_inspect_drop: { kind: "dir", folder: "D:\Games", exe: null, inside: false },
  settings_get: { gamesFolder: "D:\\Games", coverSize: 150, showBadges: true, deckEnabled: true, sort: "name", deckExcludedGames: [], deckHost: "steamdeck.local", deckUser: "deck", windowTimeout: 90, settleSeconds: 5, closeGrace: 8, collectionOrder: "local-first", historyLength: 200, maxCoverKb: 1024 },
  collections_view: { collections: [{ id: "fit-c-favourites-1", name: "Favourites", games: ["app:620", "D:\\Games\\Hades\\Hades.exe"], syncPc: false, syncDeck: true, members: ["app:620", "D:\\Games\\Hades\\Hades.exe"] }] },
  settings_integrations: { steam: { path: "C:\\Program Files (x86)\\Steam", account: "player", running: true, shortcuts: "C:\\Program Files (x86)\\Steam\\userdata\\12345678\\config\\shortcuts.vdf" }, vibepolloUrl: "https://localhost:47990", vibepolloUser: "admin", sgdbKey: true },
  deck_exclusions: [],
  clients_list: [
    { uuid: "a", name: "Steam Deck", connected: true, lastSeen: (now - 60) * 1000, perm: 117440512, displayMode: "1280x800x60", allowClientCommands: true },
    { uuid: "b", name: "Living room Shield TV with an unusually long device name", connected: false, lastSeen: (now - 86400 * 3) * 1000, perm: 33554432, displayMode: "", allowClientCommands: false },
  ],
  deck_last_run: run,
  deck_watch_runs: null,
  update_check: null,
  deck_sign_in: { auth: "password", hasPassword: true, hasKey: false },
  deck_find: "steamdeck.local",
  deck_check: "Connected to steamdeck.local as deck.",
  troubleshoot_items: [{ id: "steam", label: "Steam on this PC" }],
  troubleshoot_check: { id: "steam", label: "Steam on this PC", state: "pass", detail: "12 shortcut(s), readable and writable." },
  uninstall_preview: { game: long, total: 4_265_000_000, items: [{ label: "Game folder", bytes: 4_264_000_000, path: "D:\\Games\\Long\\" + long }, { label: "Steam Deck shortcut and artwork", note: "Removed now if the Deck is reachable, otherwise on the next Deck sync." }], leftovers: [{ label: "Saved games", bytes: 2_000_000, path: "C:\\Users\\Player\\Saved Games\\" + long, save: true }] },
};
const mock = `window.__TAURI__ = {
  core: { invoke: (command, args) => { (window.__calls ||= []).push([command, args]); const replies = (window.__replies ||= ${JSON.stringify(replies)});
    if (command === "collections_save") { replies.collections_view = { collections: args.list.map((item) => ({ ...item, id: item.id || "fit-c-" + item.name.toLowerCase().replace(/[^a-z0-9]+/g, "-"), members: item.games })) }; return Promise.resolve(replies.collections_view); }
    if (command === "update_download") { args.progress.onmessage({ done: 42, total: 100 }); return new Promise((resolve) => setTimeout(() => resolve("1.1.0"), 600)); }
    return command in replies ? Promise.resolve(replies[command]) : new Promise(() => {}); },
    Channel: class { onmessage() {} } },
  event: { listen: async (name, callback) => { (window.__fitEvents ||= {})[name] = callback; return () => {}; } },
  app: { getVersion: async () => "1.0.0" },
  window: { getCurrentWindow: () => new Proxy({}, { get: () => async () => {} }) },
};`;

const sizes = [[800, 600], [1280, 800], [1920, 1080], [2560, 1440]];
const problems = [];
const shots = [];
const axeSource = fs.readFileSync(path.join(root, "../node_modules/axe-core/axe.min.js"), "utf8");
const axeFindings = new Map();
async function audit(page, name) {
  if (!(await page.evaluate(() => !!window.axe))) await page.addScriptTag({ content: axeSource });
  const found = await page.evaluate(async () => {
    const result = await window.axe.run(document, { runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] }, resultTypes: ["violations"] });
    return result.violations.filter((item) => ["serious", "critical"].includes(item.impact)).map((item) => ({ id: item.id, impact: item.impact, targets: item.nodes.slice(0, 3).map((node) => node.target.join(" ") + " — " + (node.failureSummary || "").split("\n").slice(1, 2).join("").trim()) }));
  });
  for (const item of found) {
    const key = item.id + " " + item.targets[0];
    if (!axeFindings.has(key)) axeFindings.set(key, `axe ${item.impact} ${item.id} on ${name}: ${item.targets.join(" | ")}`);
  }
}
const hoverOut = path.join(out, "hover");
fs.mkdirSync(hoverOut, { recursive: true });
const hoverPairs = [];

function checkLayout() {
  const found = [];
  const toasts = [...document.querySelectorAll("#toasts .toast")];
  if (toasts.length > 2) found.push(toasts.length + " toasts at once");
  const focused = document.activeElement?.matches?.("input, select, textarea") ? document.activeElement.getBoundingClientRect() : null;
  for (const item of toasts) {
    const box = item.getBoundingClientRect();
    if (focused && box.right > focused.left && box.left < focused.right && box.bottom > focused.top && box.top < focused.bottom) found.push("toast covers the focused field");
  }
  for (const tile of document.querySelectorAll(".tile")) {
    const names = [...tile.querySelectorAll(".art-title, .tile-name")].filter((node) => node.getClientRects().length && getComputedStyle(node).visibility !== "hidden");
    if (names.length > 1) found.push("title shown twice on " + names[0].textContent.slice(0, 30));
  }
  const doc = document.scrollingElement;
  if (doc.scrollWidth > window.innerWidth + 1) found.push("page scrolls sideways by " + (doc.scrollWidth - window.innerWidth) + "px at " + [...document.querySelectorAll("body *")].filter((node) => node.getClientRects().length && node.getBoundingClientRect().right > window.innerWidth + 1).map((node) => node.id || node.className || node.tagName).slice(0, 3).join(", "));
  const visible = (node) => {
    const box = node.getBoundingClientRect();
    return box.width > 0 && box.height > 0 && getComputedStyle(node).visibility !== "hidden";
  };
  for (const node of document.querySelectorAll("main, .page, .settings-body, dialog[open], dialog[open] *, .shell")) {
    if (!visible(node)) continue;
    const style = getComputedStyle(node);
    if (["auto", "scroll"].includes(style.overflowX) && node.scrollWidth > node.clientWidth + 1 && !node.matches(".grid.row, .index-row, pre, .run-raw, textarea"))
      found.push("sideways scroll in " + (node.id || node.className || node.tagName));
  }
  for (const card of document.querySelectorAll(".tile, .step-row, .entry, .integration, .run-step, .uninstall-row, .title-tools, .action-bar")) {
    if (!visible(card)) continue;
    const box = card.getBoundingClientRect();
    for (const node of [card, ...card.querySelectorAll("*")]) {
      if (!visible(node) || node.closest(".badge-stack, .sr-only")) continue;
      const style = getComputedStyle(node);
      if (style.textOverflow === "ellipsis" || style.webkitLineClamp !== "none") continue;
      if (node.scrollWidth > node.clientWidth + 1 && style.overflowX !== "visible") found.push("clipped text in " + (card.className + " " + (card.textContent || "")).slice(0, 60));
      const inner = node.getBoundingClientRect();
      // A hovered or focused cover lifts and scales by 4 % (a transform, not layout), so it may overhang its tile by that much.
      const give = card.matches(".tile") && node.closest(".art") ? box.width * 0.03 + 1 : 1;
      if (style.position !== "fixed" && (inner.right > box.right + give || inner.left < box.left - give) && !card.matches(".title-tools, .action-bar"))
        found.push("spills out of " + card.className + ": " + (node.textContent || node.className).slice(0, 40));
    }
  }
  for (const stack of document.querySelectorAll(".badge-stack")) {
    const art = stack.closest(".art");
    if (!visible(art)) continue;
    const cover = art.getBoundingClientRect();
    const title = art.querySelector(".art-title");
    const range = title ? document.createRange() : null;
    range?.selectNodeContents(title);
    const text = range?.getBoundingClientRect();
    for (const badge of stack.children) {
      const box = badge.getBoundingClientRect();
      if (box.left < cover.left - 0.5 || box.right > cover.right + 0.5 || box.top < cover.top - 0.5 || box.bottom > cover.bottom + 0.5)
        found.push("badge outside cover: " + badge.title);
      if (text && box.right > text.left && box.left < text.right && box.bottom > text.top && box.top < text.bottom)
        found.push("badge covers the title: " + badge.title + " on " + title.textContent.slice(0, 30));
    }
  }
  // No label is ever cut off. Game titles may clamp to two lines, but never split a word.
  const titles = ".tile-name, .art-title";
  for (const node of document.querySelectorAll("body *")) {
    if (!node.childNodes.length || ![...node.childNodes].some((child) => child.nodeType === 3 && child.textContent.trim())) continue;
    if (!visible(node) || node.matches("input, textarea, select, option, pre, code.raw, .run-raw, script, style") || node.closest("pre, .run-raw, textarea")) continue;
    const style = getComputedStyle(node);
    if (["auto", "scroll"].includes(style.overflowX)) continue;
    const title = node.matches(titles);
    if (title) {
      if (node.scrollWidth > node.clientWidth + 1) found.push("title splits a word: " + node.textContent.slice(0, 40));
      continue;
    }
    if (node.closest(".sr-only")) continue;
    const clips = style.overflowX !== "visible" || style.textOverflow === "ellipsis" || style.webkitLineClamp !== "none";
    if (clips && (node.scrollWidth > node.clientWidth + 1 || node.scrollHeight > node.clientHeight + 2 && style.webkitLineClamp !== "none"))
      found.push("text cut off in " + (node.id ? "#" + node.id : node.className || node.tagName) + ": " + node.textContent.trim().slice(0, 40));
  }
  return found;
}

async function collectionChecks(page, size, snap) {
  const fail = (text) => problems.push(`${size} collections: ${text}`);
  const saved = () => page.evaluate(() => (window.__replies.collections_view.collections.find((item) => item.name === "Favourites") || { games: null }).games);
  const row = (name) => page.locator("#game-index .nav-row", { hasText: name }).first();
  const toastUndo = () => page.locator("#toasts .toast-undo").last();
  const undo = async () => ((await toastUndo().isVisible()) ? toastUndo().click() : fail("no Undo toast"));
  await page.evaluate(() => import("./library.js").then((module) => module.showGrid()));
  await row("All games").click();
  const rows = await page.evaluate(() => [...document.querySelectorAll("#game-index .nav-row:not(.nav-new)")].map((node) => ({ text: node.querySelector(".nav-title")?.textContent, icon: node.querySelector(".nav-icon")?.dataset.icon, title: node.title, lock: !!node.querySelector(".nav-lock") })));
  const iconOf = (text) => rows.find((row) => row.text === text)?.icon;
  if (iconOf("All games") !== "library" || iconOf("Steam games") !== "steam" || iconOf("Non-Steam games") !== "game" || iconOf("Favourites") !== "collections") fail("sidebar rows are missing their icons: " + JSON.stringify(rows));
  if (rows.some((row) => row.lock) || !/Automatic/.test(rows.find((row) => row.text === "Steam games")?.title || "")) fail("kind rows should have no lock glyph, only a tooltip");
  if (!(await page.evaluate(() => document.querySelector('#game-index .nav-row[data-collection="fit-c-favourites-1"] .collection-deck')?.title === "Syncs to Steam Deck"))) fail("a Deck-synced collection has no Steam Deck icon");
  const covers = await page.evaluate(() => [...document.querySelectorAll("#shelves .tile")].map((tile) => ({ key: tile.dataset.key, badges: tile.querySelectorAll(".cover-badge:not(.ready-everywhere)").length, ready: !!tile.querySelector(".ready-everywhere"), placeholder: tile.querySelector(".art[data-placeholder]") ? tile.querySelector(".art-title")?.textContent || "" : null, find: !!tile.querySelector(".find-art") })));
  const portal = covers.find((item) => item.key === "app:620");
  if (!portal || portal.badges || !portal.ready) fail("a game that is everywhere should have no badges and a Ready everywhere check: " + JSON.stringify(portal));
  const bare = covers.filter((item) => item.placeholder !== null);
  if (!bare.length || bare.some((item) => !item.placeholder || !item.find)) fail("placeholders need a title and Find artwork: " + JSON.stringify(bare));
  const source = page.locator("#shelves .tile", { hasText: "Game 1" }).first();
  await source.scrollIntoViewIfNeeded();
  const from = await source.boundingBox();
  const to = await row("Favourites").boundingBox();
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + from.width / 2 + 12, from.y + from.height / 2 + 12, { steps: 4 });
  await page.mouse.move(to.x + 40, to.y + to.height / 2, { steps: 12 });
  await page.mouse.move(to.x + 44, to.y + to.height / 2, { steps: 2 });
  await page.waitForTimeout(80);
  if (!(await row("Favourites").evaluate((node) => node.classList.contains("drop-target")))) fail("no drop highlight on the collection while dragging over it");
  await snap("collection-drop", 0);
  await page.mouse.up();
  await page.waitForTimeout(200);
  let games = await saved();
  if (games?.length !== 3) fail("dropping a cover on a collection did not add it: " + JSON.stringify(games));
  if (!(await toastUndo().isVisible())) fail("no Undo after adding to a collection");
  await undo();
  await page.waitForTimeout(200);
  games = await saved();
  if (games?.length !== 2) fail("Undo did not take the game back out: " + JSON.stringify(games));

  const tileFor = (name) => page.locator("#shelves .tile", { hasText: name }).first();
  await tileFor("Game 2").click({ modifiers: ["Control"] });
  await tileFor("Game 3").click({ modifiers: ["Control"] });
  await tileFor("Game 3").dragTo(row("Favourites"));
  await page.waitForTimeout(200);
  games = await saved();
  if (!games?.includes("app:1001") || !games.includes("app:1002")) fail("a Ctrl multi-select drag should add both games: " + JSON.stringify(games));
  await undo();
  await page.waitForTimeout(200);
  if ((await saved())?.length !== 2) fail("Undo did not take the dragged games back out");
  await page.keyboard.press("Escape");

  await row("Favourites").click();
  await page.waitForTimeout(100);
  await page.locator('#shelves .tile[data-key="app:620"]').dragTo(row("All games"));
  await page.waitForTimeout(200);
  games = await saved();
  if (games?.length !== 1 || games.includes("app:620")) fail("dragging a cover out of the collection did not remove it: " + JSON.stringify(games));
  await undo();
  await page.waitForTimeout(200);
  if ((await saved())?.length !== 2) fail("Undo did not put the dragged-out game back");
  const edges = await page.evaluate(() => ({ search: document.querySelector(".title-search").getBoundingClientRect().left, cover: document.querySelector("#shelves .tile").getBoundingClientRect().left }));
  if (Math.abs(edges.search - edges.cover) > 1) fail("search is not aligned with the first cover inside a collection: " + JSON.stringify(edges));

  await row("Favourites").click();
  await page.waitForTimeout(100);
  const order = () => page.evaluate(() => [...document.querySelectorAll("#shelves .tile")].map((tile) => tile.dataset.key));
  const before = await order();
  if (before[0] !== "app:620") fail("a collection should keep its own order, got " + before.join(", "));
  await page.locator("#shelves .tile").nth(1).dragTo(page.locator("#shelves .tile").nth(0));
  await page.waitForTimeout(200);
  const after = await order();
  if (after[0] !== before[1]) fail("dragging a cover onto another did not reorder: " + after.join(", "));

  await page.locator('#shelves .tile[data-key="app:620"]').click({ button: "right" });
  await page.waitForTimeout(150);
  const remove = page.locator('#game-menu [data-action="collection-remove"]');
  if (!(await remove.isVisible()) || !/Favourites/.test(await remove.textContent())) fail("the right-click menu has no Remove from Favourites");
  await page.locator('#game-menu [data-action="collection-open"]').click();
  const targets = await page.evaluate(() => [...document.querySelectorAll("#game-menu .collection-targets button")].map((node) => node.textContent + ":" + (node.getAttribute("aria-checked") || "")));
  if (!targets.some((text) => text === "Favourites:true") || !targets.includes("New collection…:")) fail("Add to collection checklist: " + targets.join(" | "));
  await snap("collection-checklist", 100);
  await remove.click();
  await page.waitForTimeout(200);
  if ((await saved())?.length !== 1) fail("Remove from collection did not remove the game");
  await undo();
  await page.waitForTimeout(200);

  await row("Favourites").click({ button: "right" });
  await page.waitForTimeout(100);
  const del = page.locator('#collection-menu [data-action="delete"]');
  const look = await del.evaluate((node) => ({ text: node.textContent.trim(), color: getComputedStyle(node).color, width: node.getBoundingClientRect().width }));
  if (look.text !== "Delete collection" || look.width < 60) fail("Delete collection is not a visible labelled item: " + JSON.stringify(look));
  await snap("collection-menu", 100);
  await del.click();
  await page.waitForTimeout(200);
  if ((await saved()) !== null) fail("Delete collection did not delete it");
  await undo();
  await page.waitForTimeout(200);
  if ((await saved())?.length !== 2) fail("Undo did not bring the collection back");

  await row("Favourites").locator(".nav-title").dblclick();
  await page.keyboard.press("Control+a");
  await page.keyboard.type("Best");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(200);
  if (!(await page.evaluate(() => window.__replies.collections_view.collections.some((item) => item.name === "Best")))) fail("double-click rename did not save");
  await row("+ New collection").click();
  await page.keyboard.type("Co-op night");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(200);
  if (!(await page.locator("#game-index .nav-row", { hasText: "Co-op night" }).count())) fail("+ New collection did not create a collection");
  await page.evaluate(() => {
    const list = window.__replies.collections_view.collections.filter((item) => item.name !== "Co-op night").map((item) => ({ ...item, name: item.name === "Best" ? "Favourites" : item.name }));
    window.__replies.collections_view = { collections: list };
    return import("./collections.js").then((module) => module.loadCollections());
  });
  await row("All games").click();
  await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
}


async function refreshChecks(page, size) {
  const fail = (text) => problems.push(`${size} refresh: ${text}`);
  await page.evaluate(() => import("./library.js").then((module) => module.showGrid()));
  await page.locator("#game-index .nav-row", { hasText: "All games" }).first().click();
  await page.evaluate(() => {
    window.__marker = "kept";
    window.__replaced = [];
    document.querySelector("main").scrollTop = 260;
    window.__observer = new MutationObserver((records) => {
      for (const record of records) for (const node of record.removedNodes) if (node.querySelector?.(".tile")) window.__replaced.push(node.querySelector(".tile").dataset.key);
    });
    window.__observer.observe(document.getElementById("shelves"), { childList: true, subtree: true });
  });
  const focusKey = "app:1003";
  await page.locator(`#shelves .tile[data-key="${focusKey}"]`).focus();
  const scrollBefore = await page.evaluate(() => document.querySelector("main").scrollTop);
  const calls = () => page.evaluate(() => (window.__calls || []).filter(([command, args]) => command === "library_job" && args.action === "scan").length);
  const scans = await calls();
  await page.keyboard.press("F5");
  await page.keyboard.press("Control+r");
  await page.waitForTimeout(150);
  if ((await calls()) < scans + 1) fail("F5 did not start a soft refresh");
  const emit = (payload) => page.evaluate((payload) => window.__fitEvents["fit://delta"]({ payload }), payload);
  await emit({ seq: 850, status: { busy: true } });
  await page.waitForTimeout(100);
  if (!(await page.evaluate(() => document.body.classList.contains("working") && getComputedStyle(document.querySelector(".titlebar"), "::after").opacity !== "0"))) fail("no progress line in the title bar while refreshing");
  await emit({ seq: 851, status: { busy: false } });
  await page.waitForTimeout(150);
  let state = await page.evaluate(() => ({ replaced: [...window.__replaced], marker: window.__marker, focus: document.activeElement?.dataset?.key, scroll: document.querySelector("main").scrollTop, loading: performance.getEntriesByType("navigation")[0]?.type }));
  if (state.marker !== "kept") fail("F5 or Ctrl+R reloaded the page");
  if (state.replaced.length) fail("a refresh with no changes replaced cards: " + state.replaced.join(", "));
  if (state.focus !== focusKey) fail("focus was lost: " + state.focus);
  if (Math.abs(state.scroll - scrollBefore) > 1) fail(`scroll moved from ${scrollBefore} to ${state.scroll}`);
  await emit({ seq: 852, upsert: [{ name: "Game 4", app_id: 1003, vibepollo: "added" }], status: { busy: false } });
  await page.waitForTimeout(150);
  state = await page.evaluate(() => ({ replaced: [...window.__replaced], focus: document.activeElement?.dataset?.key, scroll: document.querySelector("main").scrollTop }));
  if (state.replaced.join() !== focusKey) fail("one changed game should patch only its card, replaced: " + state.replaced.join(", "));
  if (state.focus !== focusKey) fail("focus did not stay on the changed card: " + state.focus);
  if (Math.abs(state.scroll - scrollBefore) > 1) fail(`scroll moved after a change from ${scrollBefore} to ${state.scroll}`);
  await page.evaluate(() => window.__observer.disconnect());
  await page.evaluate(() => import("./library.js").then((module) => module.openGame("D:\\Games\\Hades\\Hades.exe")));
  await page.waitForTimeout(100);
  if (await page.locator(".action-bar .more-dots, #more-actions, .split-arrow").count()) fail("the game page still has an overflow button");
  await page.click("#tab-files");
  await page.click("#remove-open");
  await page.waitForTimeout(100);
  const choices = await page.evaluate(() => (document.getElementById("remove-dialog").open ? [...document.querySelectorAll("#remove-choices button")].map((button) => button.textContent) : null));
  if (!choices?.includes("Uninstall…") || !choices.includes("Stop streaming")) fail("Remove… did not list the removals: " + JSON.stringify(choices));
  await page.evaluate(() => document.getElementById("remove-dialog").close());
  await page.evaluate(() => import("./library.js").then((module) => module.showGrid()));
}

export { chromium, audit, axeFindings, axeSource, base, checkLayout, collectionChecks, games, hoverOut, hoverPairs, log, long, mock, now, out, problems, refreshChecks, replies, root, run, server, shots, sizes, types };
