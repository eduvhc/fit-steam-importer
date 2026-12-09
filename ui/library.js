// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
// The library view: which scope and game are shown, the render loop, and where you were before an update.
// Its parts live in ./library/: state, grid (tiles and badges), filters (sidebar and search), selection and drag.
import { setBusy } from "./game-menu.js";
import { onSettingsChange, settings } from "./settings.js";
import { gridView, attentionText } from "./home-model.js";
/** The attention count the user hid; the note comes back when the count changes. */
let dismissedAt = 0;
let shownCount = 0;
import { renderDrawer } from "./activity.js";
import { byId, gameKey } from "./common.js";
import { onCollections, loadCollections } from "./collections.js";
import { orderedIn } from "./collections-model.js";
import { icon } from "./icons.js";
import { state, selection, key, view, beginPass, shell, reconcile, prune, cached, scopes, currentScope, selectedGames } from "./library/state.js";
import { selectAll, choose, paintSelection } from "./library/selection.js";
import { tileFor, grid } from "./library/grid.js";
import { wireTilt } from "./library/tilt.js";
import { navRow, collectionsHeading, newCollectionRow, search } from "./library/filters.js";

export { gameKey, reconcile, selectedGames };

export function selectAllShown() {
  showGrid();
  selectAll();
  byId("shelves").querySelector("[data-key]")?.focus();
}

function showGameView() {
  byId("grid-view").hidden = true;
  byId("game-view").hidden = false;
  byId("back-label").textContent = currentScope()?.title || "All games";
  document.querySelector("main").scrollTop = 0;
}

export const openedGame = () => (byId("game-view").hidden ? null : state.library.find((game) => key(game) === state.focus) || null);

export function showGrid() {
  const wasOpen = !byId("game-view").hidden;
  byId("game-view").hidden = true;
  byId("grid-view").hidden = false;
  if (wasOpen) [...byId("shelves").querySelectorAll("[data-key]")].find((tile) => tile.dataset.key === state.focus)?.focus({ preventScroll: false });
}

export function openGame(gameId) {
  const game = state.library.find((item) => key(item) === gameId);
  if (!game) return;
  if (state.scope && !currentScope()?.test(game)) setScope("");
  choose(game, {});
  showGameView();
}

function setScope(id) {
  state.scope = id;
  showGrid();
  renderShelf();
}

function renderShelf() {
  beginPass();
  const all = scopes();
  const active = currentScope();
  if (state.scope && !active) state.scope = "";
  const result = gridView(state.library, { query: search.value, sort: settings().sort || "name", inCollection: active ? active.test : () => true, order: active?.user ? (list) => orderedIn(list, active.user, key) : null });
  state.shown = result.games;
  const keys = new Set(state.shown.map(key));
  for (const item of [...selection]) if (!keys.has(item) && byId("game-view").hidden) selection.delete(item);
  if (!state.library.some((game) => key(game) === state.focus)) state.focus = state.shown[0] ? key(state.shown[0]) : "";
  const home = shell("nav:home", () => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "nav-row nav-home";
    const title = document.createElement("span");
    title.className = "nav-title";
    title.textContent = "All games";
    const number = document.createElement("span");
    number.className = "nav-count";
    button.append(icon("library", "nav-icon"), title, number);
    button.onclick = () => setScope("");
    return { button, number };
  });
  home.number.textContent = String(state.library.length);
  home.button.toggleAttribute("aria-current", !state.scope);
  const kinds = all.filter((item) => !item.user).filter((item) => state.library.some(item.test));
  const mine = all.filter((item) => item.user);
  reconcile(byId("game-index"), [
    home.button,
    ...kinds.map((item) => navRow(item, state.library.filter(item.test).length)),
    collectionsHeading(),
    ...mine.map((item) => navRow(item, state.library.filter(item.test).length)),
    newCollectionRow(),
  ]);
  byId("grid-view").dataset.collection = active?.user ? active.id : "";
  const banner = byId("attention-banner");
  banner.hidden = !result.attention || dismissedAt === result.attention;
  shownCount = result.attention;
  byId("attention-text").textContent = attentionText(result.attention);
  const empty = byId("home-empty");
  empty.hidden = !result.empty || state.busy;
  if (result.empty) {
    empty.querySelector("strong").textContent = result.empty.title;
    empty.querySelector("span").textContent = result.empty.hint;
  }
  const focusKey = document.activeElement?.dataset.key;
  const list = grid();
  list.setAttribute("aria-label", active?.title || "All games");
  const focused = document.activeElement?.closest?.("#shelves [data-key]")?.dataset.key;
  reconcile(list, state.shown.map((game) => cached("grid", game, tileFor)));
  if (focused && !document.activeElement?.closest?.("#shelves [data-key]")) [...list.querySelectorAll("[data-key]")].find((tile) => tile.dataset.key === focused)?.focus({ preventScroll: true });
  reconcile(byId("shelves"), state.shown.length ? [list] : []);
  prune();
  if (focusKey) [...list.querySelectorAll("[data-key]")].find((button) => button.dataset.key === focusKey)?.focus({ preventScroll: true });
  byId("empty").hidden = state.library.length > 0 || !state.busy;
  byId("empty").textContent = "Looking for games…";
  paintSelection();
}

byId("collapse").onclick = () => {
  const closed = document.body.classList.toggle("collapsed");
  const button = byId("collapse");
  const label = closed ? "Show sidebar" : "Hide sidebar";
  button.setAttribute("aria-expanded", String(!closed));
  button.setAttribute("aria-label", label);
  button.title = label;
};
byId("back-to-grid").onclick = () => showGrid();
wireTilt(byId("shelves"));
byId("attention-dismiss").onclick = () => {
  dismissedAt = shownCount;
  byId("attention-banner").hidden = true;
};
byId("fix-all").onclick = () => import("./fix-all.js").then((module) => module.openFixAll());

onCollections(() => renderShelf());
let loadedFor = "";

onSettingsChange(() => renderShelf());

let painted = {};

Object.assign(view, { renderShelf, setScope, showGameView, showGrid });

const PLACE = "fit.resumePlace";

// Remembers where you were so Fit reopens there after Restart to update.
function savePlace() {
  const settings = document.getElementById("settings-dialog");
  const panel = settings?.open ? settings.querySelector(".settings-nav [aria-current]")?.dataset.panel : null;
  localStorage.setItem(PLACE, JSON.stringify({ scope: state.scope, game: openedGame() ? key(openedGame()) : null, panel }));
}

window.addEventListener("fit:before-update", savePlace);

let resume = (() => {
  try { return JSON.parse(localStorage.getItem(PLACE)); } catch { return null; } finally { localStorage.removeItem(PLACE); }
})();
export const resumedPanel = () => resume?.panel || null;

function restorePlace() {
  if (!resume || !state.library.length) return;
  const { scope: saved, game } = resume;
  resume = resume.panel ? { panel: resume.panel } : null;
  if (saved && scopes().some((item) => item.id === saved)) setScope(saved);
  if (game) openGame(game);
}

export function renderLibrary(games, working, log, progress) {
  const same = painted.games === games && painted.log === log && painted.progress === progress && painted.working === working;
  if (same) return;
  state.library = games;
  state.events = log;
  state.busy = working;
  setBusy(working);
  const signature = games.map(key).join("|");
  if (!working && games.length && signature !== loadedFor) {
    loadedFor = signature;
    loadCollections(true);
  }
  if (painted.games !== games || painted.working !== working || painted.log !== log) renderShelf();
  if (resume?.scope !== undefined) restorePlace();
  renderDrawer(log, progress, games, working);
  painted = { games, log, progress, working };
}

document.addEventListener("keydown", (event) => {
  const typing = event.target.closest?.("input, textarea, select, [contenteditable]");
  if (event.key === "/" && !typing && !event.ctrlKey && !event.metaKey && !document.querySelector("dialog[open]")) {
    event.preventDefault();
    showGrid();
    const target = byId("home-search");
    target.focus();
    target.select();
    return;
  }
  if (event.key === "Escape" && !typing && !document.querySelector("dialog[open]") && byId("events-drawer").hidden && !byId("game-view").hidden) {
    showGrid();
    return;
  }
  if (event.key === "Escape") {
    if (typing && event.target.type === "search" && event.target.value) {
      event.target.value = "";
      event.target.dispatchEvent(new Event("input"));
    }
    return;
  }
});
