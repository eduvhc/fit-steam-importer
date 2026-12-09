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
      if (style.position !== "fixed" && (inner.right > box.right + 1 || inner.left < box.left - 1) && !card.matches(".title-tools, .action-bar"))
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
  await page.click("#remove-open");
  await page.waitForTimeout(100);
  const choices = await page.evaluate(() => (document.getElementById("remove-dialog").open ? [...document.querySelectorAll("#remove-choices button")].map((button) => button.textContent) : null));
  if (!choices?.includes("Uninstall…") || !choices.includes("Stop streaming")) fail("Remove… did not list the removals: " + JSON.stringify(choices));
  await page.evaluate(() => document.getElementById("remove-dialog").close());
  await page.evaluate(() => import("./library.js").then((module) => module.showGrid()));
}

const browser = await chromium.launch();
for (const [width, height] of sizes) {
  const page = await browser.newPage({ viewport: { width, height } });
  page.on("pageerror", (error) => problems.push(`${width}: page error ${error.message}`));
  await page.addInitScript(mock);
  await page.goto(base);
  await page.waitForSelector("#shelves .tile", { timeout: 10000 });
  await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
  const snap = async (name, settle = 250) => {
    await page.waitForTimeout(settle);
    const file = path.join(out, `${name}-${width}x${height}.png`);
    await page.screenshot({ path: file });
    shots.push(file);
    problems.push(...(await page.evaluate(checkLayout)).map((item) => `${width}x${height} ${name}: ${item}`));
    if (width === 1280) await audit(page, name);
  };

  await page.mouse.move(0, 0);
  await snap("home");
  // Hover audit: every title-bar button and a cover keep their box, stay inside it, don't touch neighbours,
  // animate briefly and only tint.
  {
    const targets = await page.evaluate(() => {
      const list = [...document.querySelectorAll(".titlebar button, .titlebar .kbd-hint")].filter((node) => node.offsetParent && node.getBoundingClientRect().width > 0);
      const card = document.querySelector("#shelves .tile");
      if (card) list.push(card);
      return list.map((node, index) => { node.dataset.hoverAudit = index; return index; });
    });
    for (const index of targets) {
      const selector = `[data-hover-audit="${index}"]`;
      const measure = () => page.evaluate((selector) => {
        const node = document.querySelector(selector);
        const box = node.getBoundingClientRect();
        const style = getComputedStyle(node);
        const kids = [...node.querySelectorAll("*:not(.sr-only)")].filter((kid) => kid.getBoundingClientRect().width > 0).map((kid) => Object.assign(kid.getBoundingClientRect().toJSON(), { name: kid.className }));
        const pseudo = ["::before", "::after"].map((name) => getComputedStyle(node, name)).filter((p) => p.content !== "none" && p.position === "absolute").map((p) => [parseFloat(p.top), parseFloat(p.right), parseFloat(p.width), parseFloat(p.height)]);
        const parent = node.parentElement;
        const neighbours = [...parent.children].filter((other) => other !== node && other.offsetParent && !other.matches(".titlebar-fill, [data-tauri-drag-region]")).map((other) => other.getBoundingClientRect()).filter((rect) => rect.width > 0);
        const layers = [];
        for (let up = node; up; up = up.parentElement) {
          const value = (getComputedStyle(up).backgroundColor.match(/[\d.]+/g) || []).map(Number);
          const alpha = value.length > 3 ? value[3] : value.length ? 1 : 0;
          if (alpha > 0) layers.push([...value.slice(0, 3), alpha]);
          if (alpha >= 1) break;
        }
        let mix = [23, 26, 33];
        for (const [r, g, b, a] of layers.reverse()) mix = [r, g, b].map((v, i) => v * a + mix[i] * (1 - a));
        const bg = `rgb(${mix.map(Math.round).join(", ")})`;
        return {
          name: node.id || node.className, box: [box.x, box.y, box.width, box.height], color: style.color, bg, own: style.backgroundColor,
          transition: style.transitionDuration.split(",").map((value) => parseFloat(value) * (value.includes("ms") ? 1 : 1000)),
          transform: style.transform,
          outside: kids.filter((kid) => kid.left < box.left - 0.5 || kid.right > box.right + 0.5 || kid.top < box.top - 0.5 || kid.bottom > box.bottom + 0.5).map((kid) => kid.name).concat(pseudo.filter(([top, right, w, h]) => top < 0 || right < 0 || w > box.width || h > box.height).map(() => "pseudo")),
          overlap: neighbours.filter((rect) => rect.left < box.right - 0.5 && rect.right > box.left + 0.5 && rect.top < box.bottom - 0.5 && rect.bottom > box.top + 0.5).length,
        };
      }, selector);
      await page.mouse.move(0, 0);
      await page.waitForTimeout(220);
      const before = await measure();
      const handle = await page.$(selector);
      const clip = (box) => ({ x: Math.max(0, box[0] - 8), y: Math.max(0, box[1] - 8), width: box[2] + 16, height: box[3] + 16 });
      if (width === 1280) await page.screenshot({ path: path.join(hoverOut, `${index}-normal.png`), clip: clip(before.box) });
      await handle.hover();
      await page.waitForTimeout(260);
      const after = await measure();
      if (width === 1280) { await page.screenshot({ path: path.join(hoverOut, `${index}-hover.png`), clip: clip(after.box) }); hoverPairs.push([index, before.name]); }
      const where = `${width}x${height} hover ${before.name}`;
      if (before.box[2] !== after.box[2] || before.box[3] !== after.box[3] || (!/tile/.test(before.name) && (before.box[0] !== after.box[0] || before.box[1] !== after.box[1]))) problems.push(`${where}: size or place changed ${JSON.stringify([before.box, after.box])}`);
      if (after.outside.length) problems.push(`${where}: ${after.outside.join(", ")} spill out of the hover box`);
      if (after.overlap && !/tile/.test(before.name)) problems.push(`${where}: overlaps a neighbour`);
      const longest = Math.max(...after.transition);
      if (!/tile/.test(before.name) && (longest < 80 || longest > 400)) problems.push(`${where}: transition ${longest} ms`);
      const rgb = (text) => (text.match(/[\d.]+/g) || [0, 0, 0]).slice(0, 3).map(Number);
      const lum = (c) => { const [r, g, b] = c.map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
      const contrast = (a, b) => { const [x, y] = [lum(rgb(a)), lum(rgb(b))].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
      const hue = (c) => { const [r, g, b] = rgb(c).map((v) => v / 255); const max = Math.max(r, g, b), min = Math.min(r, g, b); if (max - min < 0.15) return null; const d = max - min; return ((max === r ? (g - b) / d : max === g ? 2 + (b - r) / d : 4 + (r - g) / d) * 60 + 360) % 360; };
      if (!/tile/.test(before.name) && contrast(after.color, after.bg) < 3) problems.push(`${where}: icon contrast ${contrast(after.color, after.bg).toFixed(2)} on hover`);
      const [h1, h2] = [hue(before.own), hue(after.own)];
      if (h1 != null && h2 != null && Math.min(Math.abs(h1 - h2), 360 - Math.abs(h1 - h2)) > 40) problems.push(`${where}: hover changes hue family`);
    }
    await page.mouse.move(0, 0);
  }
  const fill = () => {
    const shelves = document.getElementById("shelves");
    const grid = shelves.querySelector(".grid");
    const tiles = [...grid.querySelectorAll(".tile")];
    const style = getComputedStyle(shelves);
    const box = shelves.getBoundingClientRect();
    const left = box.left + parseFloat(style.paddingLeft) + parseFloat(style.borderLeftWidth);
    const right = box.left + shelves.clientWidth - parseFloat(style.paddingRight);
    const top = tiles[0].getBoundingClientRect().top;
    const row = tiles.filter((tile) => Math.abs(tile.getBoundingClientRect().top - top) < 1);
    const first = row[0].getBoundingClientRect();
    const last = row.at(-1).getBoundingClientRect();
    const art = row[0].querySelector(".art").getBoundingClientRect();
    return { columns: row.length, leftGap: +(first.left - left).toFixed(1), rightGap: +(right - last.right).toFixed(1), padLeft: parseFloat(style.paddingLeft), padRight: parseFloat(style.paddingRight), cover: Math.round(art.width), ratio: +(art.height / art.width).toFixed(2) };
  };
  const checkFill = async (label) => {
    const result = await page.evaluate(fill);
    if (Math.abs(result.leftGap) > 1 || Math.abs(result.rightGap) > 1 || Math.abs(result.ratio - 1.5) > 0.02 || result.cover < 100 || result.cover > 560) problems.push(`${label} cover row does not run edge to edge: ${JSON.stringify(result)}`);
  };
  await checkFill(`${width}x${height}`);
  if (width === 1280) {
    for (const narrow of [1000, 1111, 1366, 1500]) {
      await page.setViewportSize({ width: narrow, height });
      await page.waitForTimeout(150);
      await checkFill(`resized to ${narrow}x${height}`);
    }
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(150);
  }
  for (const cover of [100, 150, 260]) {
    await page.evaluate((cover) => document.documentElement.style.setProperty("--cover", cover + "px"), cover);
    await page.waitForTimeout(100);
    await checkFill(`${width}x${height} cover ${cover}`);
    for (const tile of (await page.locator("#shelves .tile").all()).slice(0, 6)) {
      await tile.hover();
      await page.waitForTimeout(260);
      problems.push(...(await page.evaluate(checkLayout)).map((item) => `${width}x${height} cover ${cover} hover: ${item}`));
    }
    await page.mouse.move(0, 0);
  }
  await page.evaluate(() => document.documentElement.style.setProperty("--cover", "150px"));
  const home = await page.evaluate(() => [!!document.querySelector(".top-nav, #page-activity, .home-section, #game-index .index-row"), document.getElementById("attention-text").textContent, !document.getElementById("attention-banner").hidden]);
  if (home[0] || !home[2] || !/need/.test(home[1])) problems.push(`${width}x${height} home should be one grid with a slim attention banner: ${JSON.stringify(home)}`);
  const bar = await page.evaluate(() => {
    const titlebar = document.querySelector(".titlebar").getBoundingClientRect();
    const inBar = (id) => document.getElementById(id).closest(".titlebar") !== null;
    const shown = (id) => document.getElementById(id).getClientRects().length > 0;
    const firstTile = document.querySelector("#shelves .tile, #attention-banner:not([hidden])").getBoundingClientRect();
    return { height: Math.round(titlebar.height), tools: ["collapse", "home-search", "open-events", "open-settings"].every(inBar) && !document.querySelector("#home-filter-select, #all-actions, #edit-collection, .titlebar .more-dots"), search: shown("home-search"), compact: shown("search-compact"), gap: Math.round(firstTile.top - titlebar.bottom), strip: !!document.querySelector(".sidebar-head, #home-head") };
  });
  if (bar.height > 44 || !bar.tools || bar.strip || bar.gap > 24 || bar.search === bar.compact || (width < 700) !== bar.compact) problems.push(`${width}x${height} title bar toolbar: ${JSON.stringify(bar)}`);
  const aligned = async (label) => {
    const edges = await page.evaluate(() => {
      const left = (selector) => document.querySelector(selector)?.getBoundingClientRect().left;
      return { search: left(".title-search"), cover: left("#shelves .tile"), banner: left("#attention-banner:not([hidden])") };
    });
    if (Math.abs(edges.search - edges.cover) > 1 || (edges.banner != null && Math.abs(edges.banner - edges.cover) > 1)) problems.push(`${width}x${height} ${label}: search ${edges.search} is not aligned with the first cover ${edges.cover} (banner ${edges.banner})`);
  };
  await aligned("sidebar shown");
  await page.click("#collapse");
  await page.waitForTimeout(100);
  if (await page.evaluate(() => document.getElementById("sidebar").getClientRects().length > 0)) problems.push(`${width}x${height} the sidebar toggle did not hide the sidebar`);
  await aligned("sidebar hidden");
  await snap("sidebar-hidden");
  await page.click("#collapse");
  await page.click(width < 700 ? "#search-compact" : "#open-palette");
  await page.waitForTimeout(150);
  if (!(await page.evaluate(() => document.querySelector("dialog.palette, #palette-dialog")?.open))) problems.push(`${width}x${height} the search's Ctrl K button did not open the palette`);
  await page.keyboard.press("Escape");
  if (width === 1280)
    console.log("main screen at 1280x800: " + JSON.stringify(await page.evaluate(() => {
      const visible = (node) => {
        const box = node.getBoundingClientRect();
        return box.width > 0 && box.height > 0 && box.bottom > 0 && box.top < innerHeight && !node.closest("dialog:not([open]), [hidden]");
      };
      const all = [...document.querySelectorAll("button, input, select, summary")].filter(visible);
      const games = all.filter((node) => node.matches(".tile")).length;
      return { controls: all.length - games, gameButtons: games, badges: [...document.querySelectorAll(".cover-badge")].filter(visible).length };
    })));

  await page.fill("#home-search", "hades");
  await page.waitForTimeout(100);
  const searched = await page.evaluate(() => [...document.querySelectorAll("#shelves .tile")].map((tile) => tile.dataset.key));
  if (searched.length !== 1) problems.push(`${width}x${height} search did not narrow the grid: ${searched.length}`);
  await page.press("#home-search", "Enter");
  await page.waitForTimeout(100);
  if (await page.evaluate(() => document.getElementById("game-view").hidden || !/Hades/.test(document.querySelector("#game-view h1, #game-view .hero")?.textContent || ""))) problems.push(`${width}x${height} Enter in search did not open the first match`);
  await page.fill("#home-search", "portal");
  await page.waitForTimeout(100);
  if (await page.evaluate(() => document.getElementById("grid-view").hidden)) problems.push(`${width}x${height} typing in search on a game page did not return to the grid`);
  await page.press("#home-search", "Escape");
  if (await page.evaluate(() => document.getElementById("home-search").value !== "" || document.querySelectorAll("#shelves .tile").length < 5)) problems.push(`${width}x${height} Esc did not clear the search`);
  await page.evaluate(() => document.getElementById("home-search").blur());

  const tile = page.locator("#shelves .tile").filter({ hasText: "Extraordinarily" }).first();
  await tile.scrollIntoViewIfNeeded();
  await tile.hover();
  await snap("hover", 400);

  await tile.click();
  await page.mouse.move(0, 0);
  await page.evaluate(() => { document.querySelector("main").scrollTop = 0; });
  await snap("game");
  if (await page.evaluate(() => !document.getElementById("grid-view").hidden || document.getElementById("game-view").hidden)) problems.push(`${width}x${height} clicking a cover did not open the game`);
  const backEdge = await page.evaluate(() => {
    const back = document.getElementById("back-to-grid").getBoundingClientRect().left + 8;
    const search = document.querySelector(".title-search").getBoundingClientRect().left;
    return { back, search, hidden: document.querySelector(".title-search").getClientRects().length === 0 };
  });
  if (!backEdge.hidden && Math.abs(backEdge.back - backEdge.search) > 1) problems.push(`${width}x${height} the back link text ${backEdge.back} does not line up with search ${backEdge.search}`);

  await page.evaluate(() => import("./settings.js").then((module) => module.openSettings("overview")));
  await page.evaluate(() => document.querySelector("#settings-dialog input[type=number], #settings-dialog input")?.focus());
  await snap("settings");
  await page.evaluate(() => import("./activity.js").then((module) => { for (const text of ["First test notification", "Second test notification", "Test notification from Settings"]) module.toast(text, "good"); }));
  await page.waitForTimeout(300);
  const onTop = await page.evaluate(() => {
    const item = [...document.querySelectorAll("#toasts .toast")].at(-1);
    if (!item) return "no toast";
    const box = item.getBoundingClientRect();
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return item.contains(hit) ? "ok" : "covered by " + (hit?.id || hit?.className || hit?.tagName);
  });
  if (onTop !== "ok") problems.push(`${width}x${height} toast over Settings: ${onTop}`);
  await snap("settings-toast", 50);
  await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
  await page.evaluate(() => { window.__replies.update_check = { version: "1.1.0", current: "1.0.0" }; return import("./updates.js").then((module) => module.checkForUpdates({ quiet: true })); });
  const updateText = () => page.evaluate(() => [...document.querySelectorAll("#toasts .toast")].map((item) => item.querySelector(".toast-text").textContent + "|" + (item.querySelector(".toast-undo").hidden ? "" : item.querySelector(".toast-undo").textContent)).join());
  await page.waitForTimeout(150);
  const downloading = await updateText();
  if (downloading !== "Downloading update · 42%|") problems.push(`${width}x${height} update progress: ${JSON.stringify(downloading)}`);
  await snap("update-downloading", 0);
  await page.waitForTimeout(700);
  const ready = await updateText();
  if (ready !== "Update ready|Restart to update") problems.push(`${width}x${height} update ready: ${JSON.stringify(ready)}`);
  await snap("update-available", 50);
  await page.evaluate(() => { window.__replies.update_check = null; });
  await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));

  if (width < 2560) {
    for (const panel of ["library", "streaming", "deck", "about"]) {
      await page.evaluate((panel) => import("./settings.js").then((module) => module.openSettings(panel)), panel);
      await snap("settings-" + panel, 300);
      if (panel === "about") continue;
      await page.evaluate(() => document.querySelectorAll("#settings-dialog details.advanced-section").forEach((item) => (item.open = true)));
      await snap("settings-" + panel + "-advanced", 200);
      await page.evaluate(() => document.querySelectorAll("#settings-dialog details.advanced-section").forEach((item) => (item.open = false)));
    }
    await page.evaluate(() => import("./settings.js").then((module) => module.openSettings("streaming")));
    await page.waitForTimeout(300);
    const rows = await page.evaluate(() => [...document.querySelectorAll("#clients-list .client-row")].map((row) => row.querySelectorAll("button").length + (row.matches("button") ? 1 : 0)));
    if (!rows.length || rows.some((count) => count !== 1)) problems.push(`${width}x${height} device rows should have exactly one action: ${JSON.stringify(rows)}`);
    await page.click("#clients-list .client-row");
    await snap("client-sheet", 300);
    const sheetState = await page.evaluate(() => [document.querySelectorAll("#client-dialog input[type=radio]").length, document.querySelector("#client-dialog .client-customize")?.open, document.querySelector("#client-dialog .text-danger")?.textContent, document.querySelector("#client-dialog .client-display")?.open, [...document.querySelectorAll("#client-dialog legend, #client-dialog summary, #client-dialog h3")].map((node) => node.textContent.split(" ·")[0])]);
    if (sheetState[0] !== 2 || sheetState[1] !== false || !/Unpair/.test(sheetState[2]) || sheetState[3] !== false || sheetState[4].join() !== "Access,Customize,Display,Device") problems.push(`${width}x${height} device sheet: ${JSON.stringify(sheetState)}`);
    await page.evaluate(() => { document.querySelectorAll("#client-dialog details").forEach((item) => (item.open = true)); });
    await snap("client-sheet-customize", 200);
    await page.keyboard.press("Escape");
    await page.waitForTimeout(150);
    if (await page.evaluate(() => document.getElementById("client-dialog").open)) problems.push(`${width}x${height} Escape did not close the device sheet`);
    await page.evaluate(() => document.querySelector("dialog.settings")?.close());
    await page.locator("body").focus().catch(() => {});
    await page.keyboard.press("Control+k");
    await page.keyboard.type("bitrate");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(400);
    const jumped = await page.evaluate(() => [document.querySelector('.settings-panel[data-panel="deck"]').hidden, document.activeElement?.dataset.setting]);
    if (jumped[0] || jumped[1] !== "deckBitrate") problems.push(`${width}x${height} Ctrl+K bitrate did not jump to the setting: ${JSON.stringify(jumped)}`);
  }
  if (width === 1280) {
    for (const [link, target, key] of [["deck-settings", "deck", "deckEnabled"], ["sgdb-key", "library", null], ["games-folder", "library", "gamesFolder"]]) {
      const state = await page.evaluate(async ([link, page]) => {
        const module = await import("./settings.js");
        await module.openLink(link);
        await new Promise((done) => setTimeout(done, 100));
        return [document.querySelector('.settings-panel[data-panel="' + page + '"]').hidden, document.activeElement?.dataset.setting ?? document.activeElement?.id];
      }, [link, target]);
      if (state[0] || (key && state[1] !== key)) problems.push(`deep link ${link} did not open ${target}: ${JSON.stringify(state)}`);
    }
  }
  await page.evaluate(() => document.querySelector("dialog.settings")?.close());

  await page.evaluate(() => import("./library.js").then((module) => module.showGrid()));
  await page.click("#open-events");
  await snap("events", 300);
  const drawer = await page.evaluate(() => [document.getElementById("events-drawer").hidden, [...document.querySelectorAll("#activity-list .entry strong")].map((node) => node.textContent)[0], [...document.querySelectorAll("#activity-list .entry-action")].map((node) => node.textContent)]);
  if (drawer[0] || !/Vibepollo|not/.test(drawer[1] || "")) problems.push(`${width}x${height} recent activity drawer should open with problems first: ${JSON.stringify(drawer)}`);
  if (!drawer[2].includes("View sync steps")) problems.push(`${width}x${height} the drawer has no View sync steps action`);
  await page.click("#events-all");
  await snap("events-all", 200);
  await page.locator("#activity-list .entry-action", { hasText: "View sync steps" }).first().click();
  await page.waitForTimeout(300);
  const stepsOpen = await page.evaluate(() => [document.getElementById("deck-run-dialog").open, document.getElementById("events-drawer").hidden]);
  if (!stepsOpen[0] || !stepsOpen[1]) problems.push(`${width}x${height} View sync steps from the drawer: ${JSON.stringify(stepsOpen)}`);
  await page.evaluate(() => document.getElementById("deck-run-dialog")?.close());
  await page.click("#open-events");
  await page.keyboard.press("Escape");
  if (!(await page.evaluate(() => document.getElementById("events-drawer").hidden))) problems.push(`${width}x${height} Escape did not close the drawer`);

  await page.evaluate(() => import("./deck-run.js").then((module) => module.openLastRun()));
  await snap("steps", 400);
  await page.evaluate(() => document.getElementById("deck-run-dialog")?.close());

  if (width === 1280 || width === 1920) await collectionChecks(page, `${width}x${height}`, snap);
  if (width === 1280) await refreshChecks(page, `${width}x${height}`);

  await page.evaluate((name) => import("./uninstall.js").then((module) => module.openUninstall({ name, shortcut_id: 8, target: "D:\\Games\\Long\\game.exe" })), long);
  await snap("uninstall", 400);
  const confirmColors = await page.locator("#uninstall-confirm").evaluate((node) => { const style = getComputedStyle(node); return [style.color, style.backgroundColor]; });
  if (confirmColors[0] === confirmColors[1]) fail("the Uninstall button's label has the same colour as its background: " + confirmColors[0]);
  await page.evaluate(() => document.getElementById("uninstall-dialog")?.close());
  await page.evaluate(() => import("./fix-all.js").then((module) => module.openFixAll()));
  await snap("fix-all", 400);
  await page.evaluate(() => document.getElementById("fix-all-dialog")?.close());
  await page.evaluate(() => {
    const data = new DataTransfer();
    data.items.add(new File(["MZ"], "game.exe"));
    document.dispatchEvent(new DragEvent("dragenter", { dataTransfer: data, bubbles: true }));
  });
  await snap("drop", 200);
  await page.evaluate(() => {
    const data = new DataTransfer();
    data.items.add(new File(["MZ"], "game.exe"));
    document.dispatchEvent(new DragEvent("dragleave", { dataTransfer: data, bubbles: true }));
  });
  if (await page.evaluate(() => !document.getElementById("drop-overlay").hidden)) problems.push(`${width}x${height} drop overlay stays after the drag leaves`);
  await page.mouse.move(0, 0);
  await page.locator("body").focus().catch(() => {});
  await page.keyboard.press("Control+k");
  await page.keyboard.type("deck addr");
  await snap("palette", 200);
  await page.keyboard.press("Escape");
  await page.click("#home-search");
  await page.keyboard.type("game");
  await page.waitForTimeout(150);
  const found = await page.evaluate(() => [...document.querySelectorAll("#search-results .search-group, #search-results .search-option .search-label")].map((node) => (node.classList.contains("search-group") ? "#" : "") + node.textContent));
  if (found[0] !== "#Games" || !found.includes("#Settings") || !found.includes("Games from other folders") || found.indexOf("#Settings") < found.indexOf("#Games")) problems.push(`${width}x${height} title search groups: ${JSON.stringify(found)}`);
  await snap("search", 100);
  await page.keyboard.press("Control+a");
  await page.keyboard.type("deck addr");
  await page.waitForTimeout(100);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(400);
  const landed = await page.evaluate(() => [document.getElementById("settings-dialog").open, !document.querySelector('.settings-panel[data-panel="deck"]').hidden, document.getElementById("home-search").value]);
  if (!landed[0] || !landed[1] || landed[2]) problems.push(`${width}x${height} picking a setting from search: ${JSON.stringify(landed)}`);
  await page.evaluate(() => document.getElementById("settings-dialog").close());
  await page.mouse.move(0, 0);
  await page.evaluate(() => import("./deck-setup.js").then((module) => module.openDeckSetup()));
  await page.waitForTimeout(200);
  const sheet = await page.evaluate(() => [document.getElementById("deck-setup-how").textContent, [...document.querySelectorAll("#deck-setup-steps code")].map((node) => node.textContent).join("|"), document.getElementById("deck-setup-key").hidden, document.getElementById("deck-setup-trust").hidden]);
  if (sheet[0] !== "Fit signs in with the Deck password." || sheet[1] !== "passwd|sudo systemctl enable --now sshd" || sheet[2] || !sheet[3]) problems.push(`${width}x${height} deck setup sheet: ${JSON.stringify(sheet)}`);
  await snap("deck-setup", 100);
  await page.evaluate(() => {
    const original = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (command, args) => (command === "deck_check" ? Promise.reject("The Deck's SSH host key changed. If you reset or reinstalled the Deck, open Settings → Steam Deck → Set up connection and choose Trust the new key.") : original(command, args));
    window.__restoreDeckInvoke = () => (window.__TAURI__.core.invoke = original);
  });
  await page.click("#deck-setup-test");
  await page.waitForTimeout(300);
  const trust = await page.evaluate(() => [document.getElementById("deck-setup-trust").hidden, document.getElementById("deck-setup-result").dataset.tone]);
  if (trust[0] || trust[1] !== "bad") problems.push(`${width}x${height} a host key change should offer Trust the new key: ${JSON.stringify(trust)}`);
  await snap("deck-setup-host-key", 100);
  await page.evaluate(() => { window.__restoreDeckInvoke(); document.getElementById("deck-setup-dialog").close(); });

  if (width === 1280) {
    // Chaos: one screenshot per failure state, all from mocked replies.
    const ok = (id, label, detail) => ({ id, label, state: "pass", detail });
    const bad = (id, label, detail, fix, state = "fail") => ({ id, label, state, detail, fix, doc: "https://github.com/eduvhc/fit-steam-importer/blob/main/docs/troubleshooting.md#x" });
    const healthy = [
      ok("settings", "Settings file", "Saved and readable."), ok("steam", "Steam on this PC", "12 shortcut(s), readable and writable."),
      ok("collections", "Collections", "Saved and readable."), ok("vibepollo", "Vibepollo", "Signed in · 14 app(s)"), ok("network", "Network and artwork sources", "The Steam store answers."),
      ok("deck-found", "Deck on the network", "steamdeck.local answers to its name."), ok("deck-ssh", "SSH port on the Deck", "Port 22 is open."),
      ok("deck-sign-in", "Signing in to the Deck", "Signed in as deck."), ok("deck-space", "Space on the Deck", "41.2 GB free."), ok("deck-steam", "Steam on the Deck", "Steam is installed and signed in."),
    ];
    const skip = (ids) => Object.fromEntries(ids.map((id) => [id, { state: "skip", detail: "Needs a working sign-in first." }]));
    const states = {
      "all-good": {},
      "ssh-not-configured": { "deck-found": bad("deck-found", "Deck on the network", "No Deck address yet. Open Set up connection and use Find my Deck.", "deck-setup"), ...skip(["deck-ssh", "deck-sign-in", "deck-space", "deck-steam"]) },
      "wrong-password": { "deck-sign-in": bad("deck-sign-in", "Signing in to the Deck", "Wrong Deck password. Open Settings → Steam Deck → Set up connection and enter the Deck password again.", "deck-setup"), ...skip(["deck-space", "deck-steam"]) },
      "host-key-changed": { "deck-sign-in": bad("deck-sign-in", "Signing in to the Deck", "The Deck's SSH host key changed. If you reset or reinstalled the Deck, choose Trust the new key.", "deck-setup"), ...skip(["deck-space", "deck-steam"]) },
      "deck-offline": { "deck-ssh": bad("deck-ssh", "SSH port on the Deck", "The Deck did not answer on port 22. Wake it and try again.", "retry"), "deck-sign-in": bad("deck-sign-in", "Signing in to the Deck", "Deck asleep or offline. Wake the Steam Deck and keep it on the same network as this PC.", "retry"), ...skip(["deck-space", "deck-steam"]) },
      "ssh-off": { "deck-ssh": bad("deck-ssh", "SSH port on the Deck", "SSH is off on the Deck. In Desktop Mode, open Konsole and run sudo systemctl enable --now sshd.", "retry"), ...skip(["deck-sign-in", "deck-space", "deck-steam"]) },
      "deck-disk-full": { "deck-space": bad("deck-space", "Space on the Deck", "Only 12 MB free. Free some space on the Deck; artwork needs room.", "retry") },
      "steam-missing": { steam: bad("steam", "Steam on this PC", "Steam was not found in the registry. Install Steam or sign in to it once, then check again.", "redetect-steam") },
      "steam-locked": { steam: bad("steam", "Steam on this PC", "Steam's shortcuts file is read-only, so Fit cannot add games. Clear Read-only in its Properties.", "redetect-steam", "warn") },
      "settings-damaged": { settings: bad("settings", "Settings file", "The settings file is damaged, so Fit is using its defaults. Repair saves a copy of the damaged file and writes a clean one.", "repair-settings") },
      "collections-damaged": { collections: bad("collections", "Collections", "The collections file is damaged. Fit keeps a copy and starts from an empty list the next time you change one.", "retry") },
      "vibepollo-down": { vibepollo: bad("vibepollo", "Vibepollo", "Vibepollo is not answering. Make sure it is running on this PC, then retry.", "retry") },
      "vibepollo-auth": { vibepollo: bad("vibepollo", "Vibepollo", "Vibepollo did not accept the saved password. Sign in again.", "vibepollo-sign-in") },
      "vibepollo-garbage": { vibepollo: bad("vibepollo", "Vibepollo", "Vibepollo answered with something Fit does not understand. Update Vibepollo, then retry.", "retry") },
      "no-network": { network: bad("network", "Network and artwork sources", "No internet connection, so Fit cannot download covers. Your games still work; check the connection and retry.", "retry") },
      "rate-limited": { network: bad("network", "Network and artwork sources", "The Steam store asked Fit to slow down. Covers will load again in a few minutes.", "retry", "warn") },
    };
    states["everything-down"] = { ...states["steam-missing"], ...states["vibepollo-down"], ...states["no-network"], ...states["deck-offline"], ...states["settings-damaged"] };
    await page.evaluate((healthy) => {
      const original = window.__TAURI__.core.invoke;
      window.__chaos = {};
      window.__TAURI__.core.invoke = (command, args) => {
        if (command === "troubleshoot_items") return Promise.resolve(healthy.map(({ id, label }) => ({ id, label })).concat([{ id: "updates", label: "Updates" }]));
        if (command === "troubleshoot_check") {
          const base = healthy.find((item) => item.id === args.id);
          return new Promise((resolve) => setTimeout(() => resolve({ ...base, ...(window.__chaos[args.id] || {}) }), 5));
        }
        if (command === "update_check") return Promise.resolve(null);
        if (command === "report_preview") return Promise.resolve({ summary: "Fit Steam Importer 1.0.0\nWindows 11 Pro 25H2 (build 26300)\n\n" + (args.context || "") + "\n\nLast Deck run: sync · failed\n  Connect Failed: Deck asleep or offline\n  Host: deck@<ip>", files: [{ name: "report.txt", text: "Checks\n[ok] Steam C:\\Users\\<user>\\Steam" }, { name: "debug.log", text: "12:01 scan · 14 games\n12:02 Deck <ip> timed out" }] });
        return original(command, args);
      };
      window.__restoreChaos = () => (window.__TAURI__.core.invoke = original);
    }, healthy);
    for (const [name, failing] of Object.entries(states)) {
      await page.evaluate(async ([failing]) => {
        window.__chaos = failing;
        const module = await import("./support.js");
        document.getElementById("troubleshoot-dialog").close();
        await module.openTroubleshoot();
      }, [failing]);
      await page.waitForTimeout(150);
      const seen = await page.evaluate(() => ({
        open: document.getElementById("troubleshoot-dialog").open,
        summary: document.getElementById("troubleshoot-summary").textContent,
        rows: [...document.querySelectorAll("#troubleshoot-steps .setup-row")].map((row) => [row.dataset.state, row.querySelector(".support-tools .play, .support-tools .secondary-button")?.textContent || "", row.textContent]),
      }));
      const failed = seen.rows.filter(([state]) => state === "fail" || state === "warn");
      if (!seen.open) problems.push(`chaos ${name}: the troubleshooter did not open`);
      if (name === "all-good" ? seen.summary !== "Everything looks good." : !/need(s)? attention/.test(seen.summary)) problems.push(`chaos ${name}: summary ${JSON.stringify(seen.summary)}`);
      if (failed.some(([, fix]) => !fix)) problems.push(`chaos ${name}: a problem without a fix: ${JSON.stringify(failed)}`);
      if (seen.rows.some(([state, , text]) => state === "running" || /os error|panicked|undefined/.test(text))) problems.push(`chaos ${name}: raw or stuck rows ${JSON.stringify(seen.rows)}`);
      await snap(`chaos-${name}`, 50);
    }
    await page.evaluate(() => document.getElementById("troubleshoot-dialog").close());
    await page.evaluate(async () => {
      document.querySelectorAll(".toast").forEach((item) => item.remove());
      (await import("./activity.js")).toast("Could not reach Vibepollo at https://localhost:47990/api/apps: error sending request for url (https://localhost:47990/api/apps): connection refused (os error 10061)", "bad");
    });
    await page.waitForTimeout(100);
    const toastSeen = await page.evaluate(() => {
      const item = [...document.querySelectorAll("#toasts .toast")].pop();
      return { text: item?.querySelector(".toast-text")?.textContent, buttons: [...(item?.querySelectorAll("button.toast-undo") || [])].map((button) => button.textContent) };
    });
    if (toastSeen.text !== "Could not reach Vibepollo.") problems.push("chaos error toast shows raw text: " + JSON.stringify(toastSeen));
    if (toastSeen.buttons.join("|") !== "Troubleshoot|Report problem") problems.push("chaos error toast actions: " + JSON.stringify(toastSeen));
    await snap("chaos-error-toast", 50);
    await page.evaluate(() => [...document.querySelectorAll("#toasts .toast button.toast-undo")].pop()?.click());
    await page.waitForTimeout(300);
    const report = await page.evaluate(() => ({ open: document.getElementById("report-dialog").open, title: document.getElementById("report-title").value, summary: document.getElementById("report-summary").textContent, files: document.querySelectorAll("#report-files details").length }));
    if (!report.open || !report.title || !report.summary.includes("<ip>") || report.files !== 2 || /os error/.test(report.summary)) problems.push("report preview: " + JSON.stringify(report));
    await snap("report-preview", 50);
    await page.evaluate(() => { document.getElementById("report-dialog").close(); window.__restoreChaos(); document.querySelectorAll(".toast").forEach((item) => item.remove()); });
  }
  if (width === 1280) {
    // Live presence and notification repeats, all through delta events.
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
    let seq = 2000;
    const delta = (body) => page.evaluate(([body, seq]) => window.__fitEvents["fit://delta"]({ payload: { seq, ...body } }), [body, ++seq]);
    const state = () => page.evaluate(() => ({ chip: document.getElementById("deck-chip").getAttribute("aria-label"), toasts: [...document.querySelectorAll("#toasts .toast .toast-text")].map((node) => node.textContent) }));
    await delta({ status: { deckOnline: true, vibepolloUp: true, networkOnline: true } });
    await page.waitForTimeout(100);
    await delta({ status: { deckOnline: false } });
    await delta({ status: { deckOnline: false } });
    await page.waitForTimeout(150);
    let seen = await state();
    if (seen.chip !== "Deck offline" || seen.toasts.filter((text) => text === "Steam Deck went offline").length !== 1) problems.push("live: Deck offline " + JSON.stringify(seen));
    await snap("live-deck-offline", 50);
    await delta({ status: { deckOnline: true } });
    await page.waitForTimeout(150);
    seen = await state();
    if (seen.chip !== "Deck online" || seen.toasts.filter((text) => text === "Steam Deck connected").length !== 1) problems.push("live: Deck online " + JSON.stringify(seen));
    await delta({ status: { networkOnline: false, vibepolloUp: false } });
    await page.waitForTimeout(150);
    seen = await state();
    if (!seen.toasts.some((text) => text.startsWith("No internet")) || !seen.toasts.includes("Vibepollo stopped answering")) problems.push("live: network and Vibepollo " + JSON.stringify(seen));
    await snap("live-services-down", 50);
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
    for (let i = 0; i < 3; i++) { await page.keyboard.press("F5"); await page.waitForTimeout(60); }
    const entry = { time: Math.floor(Date.now() / 1000), kind: "deck-failed", game: null, message: "Deck sync failed", detail: "" };
    await delta({ append: [entry] });
    await delta({ append: [entry] });
    await page.evaluate(async () => { const { toast } = await import("./activity.js"); toast("Could not reach the Deck.", "bad"); toast("Could not reach the Deck.", "bad"); });
    await page.waitForTimeout(250);
    seen = await state();
    const count = (text) => seen.toasts.filter((item) => item === text).length;
    if (count("Could not reach the Deck.") !== 1 || seen.toasts.length > 2) problems.push("live: repeated notifications " + JSON.stringify(seen));
    await snap("live-no-repeats", 50);
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
    await delta({ status: { networkOnline: true, vibepolloUp: true } });
    await page.waitForTimeout(100);
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
  }  if (width === 1280) {
    await page.keyboard.press("Control+k");
    await page.keyboard.type("hades");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(200);
    const opened = await page.evaluate(() => [document.getElementById("featured")?.textContent, document.getElementById("palette-dialog").open]);
    if (opened[0] !== "Hades" || opened[1]) problems.push("Ctrl+K, typing and Enter did not open Hades: " + JSON.stringify(opened));
    await page.keyboard.press("Control+k");
    await page.keyboard.type("troubleshoot");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(300);
    if (!(await page.evaluate(() => document.getElementById("troubleshoot-dialog").open))) problems.push("the palette did not run Troubleshoot from the keyboard");
    await page.evaluate(() => document.getElementById("troubleshoot-dialog")?.close());
  }
  if (width === 1280) {
    const undo = await page.evaluate(async () => {
      const menu = await import("./game-menu.js");
      const { store } = await import("./live.js");
      const game = store.get().games.find((item) => item.name === "Hades");
      window.__calls = [];
      document.querySelectorAll(".toast").forEach((item) => item.remove());
      const removal = menu.runBulk(false, "vibepollo", [game]);
      await new Promise((resolve) => setTimeout(resolve, 50));
      const confirmOpen = document.getElementById("confirm-dialog").open;
      window.__fitEvents["fit://delta"]({ payload: { seq: 5900, status: { busy: true } } });
      window.__fitEvents["fit://delta"]({ payload: { seq: 5901, status: { busy: false, undo: 4242 } } });
      await removal;
      await new Promise((resolve) => setTimeout(resolve, 600));
      const button = document.querySelector("#toasts .toast-undo");
      const text = button?.closest(".toast").textContent;
      button?.click();
      await new Promise((resolve) => setTimeout(resolve, 50));
      return { confirmOpen, text, calls: window.__calls.map(([command, args]) => command + (args?.id ? ":" + args.id : "")) };
    });
    if (undo.confirmOpen) problems.push("removal still asks for confirmation");
    if (!undo.text?.includes("Stopped streaming")) problems.push("no Undo notification after a removal: " + undo.text);
    if (!undo.calls.includes("library_undo_removal:4242")) problems.push("Undo did not call undo_removal: " + undo.calls.join(", "));
    await page.evaluate(async () => {
      const menu = await import("./game-menu.js");
      const { store } = await import("./live.js");
      await menu.setDeck([store.get().games[0]], false);
    });
    await snap("undo-toast", 300);
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
  }
  await page.close();
}
// 200% text zoom: a 1280x800 window at 200% is 640x400 CSS pixels. Main screens must still fit, with nothing clipped.
{
  const zoom = await browser.newPage({ viewport: { width: 640, height: 400 }, deviceScaleFactor: 2 });
  zoom.on("pageerror", (error) => problems.push(`zoom: page error ${error.message}`));
  await zoom.addInitScript(mock);
  await zoom.goto(base);
  await zoom.waitForSelector("#shelves .tile");
  const zoomShot = async (name) => {
    await zoom.waitForTimeout(250);
    const file = path.join(out, `zoom200-${name}.png`);
    await zoom.screenshot({ path: file });
    shots.push(file);
    problems.push(...(await zoom.evaluate(checkLayout)).map((item) => `200% zoom ${name}: ${item}`));
    await audit(zoom, "zoom200-" + name);
  };
  await zoomShot("home");
  await zoom.evaluate(() => import("./settings.js").then((module) => module.openSettings("about")));
  await zoomShot("settings-about");
  await zoom.evaluate(() => document.getElementById("settings-dialog").close());
  // Keyboard only: Tab to a cover, open its menu with Shift+F10, reach Add to collection.
  await zoom.evaluate(() => document.querySelector("#shelves .tile").focus());
  await zoom.keyboard.press("Shift+F10");
  await zoom.waitForTimeout(150);
  const menu = await zoom.evaluate(() => ({ open: !document.getElementById("game-menu")?.hidden, focus: document.activeElement?.textContent?.trim(), add: !!document.querySelector('#game-menu [data-action="collection-open"]') }));
  if (!menu.open || !menu.add) problems.push("keyboard: Shift+F10 on a cover did not open its menu with Add to collection " + JSON.stringify(menu));
  await zoomShot("keyboard-menu");
  await zoom.keyboard.press("Escape");
  await zoom.close();
}
const PERF_GAMES = 5000;
const many = Array.from({ length: PERF_GAMES }, (_, index) => ({
  name: "Fake game " + String(index).padStart(4, "0"),
  ...(index % 3 ? { app_id: 5000 + index } : { shortcut_id: 9000 + index, target: "D:\\Games\\Fake" + index + "\\game.exe" }),
  vibepollo: index % 4 ? "synced" : null,
  deck: index % 5 === 0,
}));
const manyCollections = Array.from({ length: 50 }, (_, index) => ({ id: "fit-c-perf-" + index, name: "Collection " + index, games: many.filter((_, game) => game % 50 === index).slice(0, 80).map((game) => (game.app_id != null ? "app:" + game.app_id : game.target)), syncPc: false, syncDeck: index % 2 === 0 }));
const perfMock = mock.replace(JSON.stringify(replies), JSON.stringify({ ...replies, library_snapshot: { ...replies.library_snapshot, games: many, log: [] }, collections_view: { collections: manyCollections } }));
const perfPage = await browser.newPage({ viewport: { width: 1280, height: 800 } });
perfPage.on("pageerror", (error) => problems.push(`perf: page error ${error.message}`));
await perfPage.addInitScript(perfMock);
const loadStart = Date.now();
await perfPage.goto(base);
await perfPage.waitForSelector("#shelves .tile", { timeout: 20000 });
const firstCovers = Date.now() - loadStart;
const domTiles = await perfPage.evaluate(() => document.querySelectorAll("#shelves .tile").length);
const timings = await perfPage.evaluate(async () => {
  const frame = () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const median = (values) => values.sort((a, b) => a - b)[Math.floor(values.length / 2)];
  const measure = async (action) => {
    const runs = [];
    for (let run = 0; run < 7; run++) {
      await frame();
      const start = performance.now();
      await action(run);
      await frame();
      runs.push(performance.now() - start);
    }
    return Math.round(median(runs) * 10) / 10;
  };
  const delta = window.__fitEvents["fit://delta"];
  let seq = 100;
  const idle = await measure(() => {});
  const net = async (action) => Math.max(0, Math.round(((await measure(action)) - idle) * 10) / 10);
  return {
    "game update": await net((run) => delta({ payload: { seq: ++seq, upsert: [{ name: "Fake game 001 " + run, app_id: 5001, vibepollo: run % 2 ? "added" : "synced" }] } })),
    "new activity": await net((run) => delta({ payload: { seq: ++seq, append: [{ kind: "ok", message: "Pushed " + run, time: Math.floor(Date.now() / 1000), detail: "" }] } })),
    "sidebar filter": await net((run) => {
      document.querySelectorAll("#game-index .nav-row")[run % 2 ? 1 : 0].click();
    }),
    "search typing": await net((run) => {
      const box = document.getElementById("home-search");
      box.value = run % 2 ? "Fake game 1" : "";
      box.dispatchEvent(new Event("input"));
    }),
    "search one key": await net((run) => {
      const box = document.getElementById("home-search");
      box.value = run % 2 ? "Fake game 12" : "Fake game 1";
      box.dispatchEvent(new Event("input"));
    }),
    "search one key": await net((run) => {
      const box = document.getElementById("home-search");
      box.value = run % 2 ? "Fake game 12" : "Fake game 1";
      box.dispatchEvent(new Event("input"));
    }),
    "open a game": await net(async (run) => {
      (await import("./library.js")).showGrid();
      document.querySelectorAll("#shelves .tile")[run].click();
    }),
  };
});


const scrolling = await perfPage.evaluate(async () => {
  (await import("./library.js")).showGrid();
  const box = document.getElementById("home-search");
  box.value = "";
  box.dispatchEvent(new Event("input"));
  await new Promise((resolve) => setTimeout(resolve, 300));
  let scroller = document.getElementById("shelves");
  while (scroller && !(scroller.scrollHeight > scroller.clientHeight + 200 && /auto|scroll/.test(getComputedStyle(scroller).overflowY))) scroller = scroller.parentElement;
  scroller ||= document.scrollingElement;
  const long = [];
  const observer = new PerformanceObserver((list) => long.push(...list.getEntries().map((entry) => entry.duration)));
  try { observer.observe({ type: "longtask", buffered: false }); } catch {}
  let frames = 0;
  const start = performance.now();
  await new Promise((resolve) => {
    const step = () => {
      frames++;
      scroller.scrollTop += 120;
      if (performance.now() - start < 2000) requestAnimationFrame(step); else resolve();
    };
    requestAnimationFrame(step);
  });
  observer.disconnect();
  return { fps: Math.round((frames * 1000) / (performance.now() - start)), longest: Math.round(Math.max(0, ...long)), longTasks: long.length, height: scroller.scrollHeight };
});
await perfPage.close();
console.log(`perf (${PERF_GAMES} games, 50 collections) first covers: ${firstCovers} ms, tiles in the DOM: ${domTiles}`);
console.log(`perf (${PERF_GAMES} games) scrolling: ${scrolling.fps} fps, ${scrolling.longTasks} long task(s), longest ${scrolling.longest} ms, height ${scrolling.height}`);
const BUDGETS = { "search one key": 50, "search typing": 50, "game update": 50, "new activity": 50, "sidebar filter": 100, "open a game": 100 };
const slack = process.env.CI ? 3 : 1;
for (const [name, ms] of Object.entries(timings)) {
  console.log(`perf (${PERF_GAMES} games) ${name}: ${ms} ms of work (two-frame wait removed)`);
  const limit = (BUDGETS[name] || 100) * slack;
  if (ms > limit) problems.push(`perf: ${name} took ${ms} ms with ${PERF_GAMES} games (limit ${limit} ms)`);
}
if (firstCovers > 1000 * slack) problems.push(`perf: first covers took ${firstCovers} ms (limit ${1000 * slack} ms)`);
if (scrolling.longest > 100 * slack) problems.push(`perf: a ${scrolling.longest} ms long task while scrolling (limit ${100 * slack} ms)`);
problems.push(...axeFindings.values());
console.log(`axe: ${axeFindings.size} serious or critical finding(s)`);
await browser.close();
server.close();
fs.writeFileSync(path.join(hoverOut, "pairs.json"), JSON.stringify(hoverPairs));

for (const file of shots) console.log(file);
if (problems.length) {
  console.log([...new Set(problems)].join("\n"));
  process.exit(1);
}
console.log("No layout problems found in " + shots.length + " screenshots.");
