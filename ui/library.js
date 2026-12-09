// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { showGameMenu, showBulkMenu, setBusy, setMenuCollection } from "./game-menu.js";
import { renderHeader } from "./game-header.js";
import { settings, onSettingsChange } from "./settings.js";
import { glyph, coverState, summary } from "./status.js";
import { badgeStack, stackLayout, statusState, gridView, attentionText, STATUS_LABELS, badgeLegend, gridStep, READY_EVERYWHERE } from "./home-model.js";
import { renderActivity, renderDrawer } from "./activity.js";
import { byId, gameKey } from "./common.js";
import {
  collectionsView,
  onCollections,
  loadCollections,
  removeFrom,
  moveCollection,
  makeDraggable,
  makeDropTarget,
  dragging,
  reorderIn,
  createCollection,
  renameCollection,
} from "./collections.js";
import { orderedIn, KIND_HINT } from "./collections-model.js";
import { openCollectionMenu } from "./collection-menu.js";
import { blankCovers } from "./fix-all.js";
import { icon } from "./icons.js";

let library = [];
let events = [];
let busy = false;
let focus = "";
let anchor = "";
let scope = "";
let shown = [];
const selection = new Set();
let naming = null;
let renaming = "";

export { gameKey };
const key = gameKey;
const nodes = new Map();
const shells = new Map();
let used = new Set();

function cached(scope, game, make) {
  const id = scope + "|" + key(game);
  const current = settings();
  const signature = JSON.stringify(game) + "|" + current.coverSize + "|" + current.deckEnabled + "|" + current.showBadges;
  used.add(id);
  const hit = nodes.get(id);
  if (hit && hit.signature === signature) return hit.node;
  const node = make(game);
  nodes.set(id, { signature, node });
  return node;
}

function shell(id, make) {
  used.add("shell|" + id);
  if (!shells.has(id)) shells.set(id, make());
  return shells.get(id);
}

export function reconcile(parent, children) {
  const wanted = new Set(children);
  for (const node of [...parent.childNodes]) if (!wanted.has(node)) node.remove();
  children.forEach((child, index) => {
    if (parent.childNodes[index] !== child) parent.insertBefore(child, parent.childNodes[index] || null);
  });
}

function prune() {
  for (const id of nodes.keys()) if (!used.has(id)) nodes.delete(id);
  for (const id of shells.keys()) if (!used.has("shell|" + id)) shells.delete(id);
}

const KINDS = [
  { id: "local", title: "Non-Steam games", test: (game) => game.app_id == null },
  { id: "steam", title: "Steam games", test: (game) => game.app_id != null },
];

export const selectedGames = () => library.filter((game) => selection.has(key(game)));

function describe(game) {
  return (game.app_id == null ? "Non-Steam game" : "Steam game") + " · " + STATUS_LABELS[statusState(game)] + " · " + summary(game);
}

function wire(button, game) {
  button.dataset.key = key(game);
  button.setAttribute("aria-selected", String(selection.has(key(game))));
  button.onclick = (event) => {
    choose(game, event);
    if (!(event.ctrlKey || event.metaKey || event.shiftKey)) showGameView();
  };
  button.oncontextmenu = (event) => {
    if (!selection.has(key(game))) choose(game, {});
    setMenuCollection(userScope());
    const chosen = selectedGames();
    if (chosen.length > 1) showBulkMenu(event, chosen, null, button);
    else showGameMenu(event, game, button, busy);
  };
  makeDraggable(button, () => (selection.has(key(game)) ? [...selection] : [key(game)]), userScope);
  button.addEventListener("dragover", (event) => {
    const moving = dragging();
    if (!moving || !userScope() || moving.source !== userScope() || moving.keys.includes(key(game))) return;
    event.preventDefault();
    event.stopPropagation();
    event.dataTransfer.dropEffect = "move";
    button.classList.add("drop-before");
  });
  button.addEventListener("dragleave", () => button.classList.remove("drop-before"));
  button.addEventListener("drop", (event) => {
    const moving = dragging();
    button.classList.remove("drop-before");
    if (!moving || !userScope() || moving.source !== userScope()) return;
    event.preventDefault();
    event.stopPropagation();
    reorderIn(userScope(), moving.keys, key(game));
  });
  button.onkeydown = (event) => {
    if (event.key === "Delete" && userScope()) {
      event.preventDefault();
      removeFrom(userScope(), selection.has(key(game)) ? [...selection] : [key(game)]);
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "a") {
      event.preventDefault();
      selectAll();
    }
  };
}

function placeholder(art, game) {
  if (art.querySelector(":scope > b")) return;
  const name = document.createElement("b");
  const title = document.createElement("span");
  title.className = "art-title";
  title.textContent = game.name;
  const find = document.createElement("span");
  find.className = "find-art";
  find.textContent = "Find artwork";
  find.onclick = (event) => {
    event.stopPropagation();
    import("./artwork.js").then((module) => module.openArtwork(game));
  };
  name.append(title, find);
  art.prepend(name);
  art.dataset.placeholder = "true";
}

function isBlank(image) {
  try {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 12;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    context.drawImage(image, 0, 0, 12, 12);
    const data = context.getImageData(0, 0, 12, 12).data;
    let min = 255;
    let max = 0;
    for (let index = 0; index < data.length; index += 4) {
      const light = data[index] * 0.3 + data[index + 1] * 0.59 + data[index + 2] * 0.11;
      min = Math.min(min, light);
      max = Math.max(max, light);
    }
    return max - min < 10;
  } catch {
    return false;
  }
}

function tileFor(game) {
  const item = document.createElement("li");
  item.setAttribute("role", "presentation");
  const button = document.createElement("button");
  button.className = "tile";
  button.setAttribute("role", "option");
  const spoken = document.createElement("span");
  spoken.className = "sr-only";
  spoken.textContent = " · " + describe(game);
  button.append(spoken);
  const art = document.createElement("span");
  art.className = "art";
  art.dataset.state = coverState(game);
  if (game.cover) {
    const image = document.createElement("img");
    image.src = game.cover;
    image.alt = "";
    image.loading = "lazy";
    image.decoding = "async";
    image.onload = () => {
      if (!isBlank(image)) return blankCovers.delete(key(game));
      blankCovers.add(key(game));
      image.remove();
      placeholder(art, game);
    };
    art.append(image);
  } else placeholder(art, game);
  art.append(badges(game));
  const title = document.createElement("span");
  title.className = "tile-name";
  title.textContent = game.name;
  title.onmouseenter = () => {
    title.title = title.scrollHeight > title.clientHeight + 1 || title.scrollWidth > title.clientWidth + 1 ? game.name : "";
  };
  button.append(art, title, spoken);
  wire(button, game);
  item.append(button);
  return item;
}

function scopes() {
  const steamFirst = settings().collectionOrder === "steam-first";
  const kinds = (steamFirst ? [...KINDS].reverse() : KINDS).map((item) => ({ ...item, user: null }));
  const mine = collectionsView().collections.map((collection) => {
    const members = new Set(collection.members);
    return { id: collection.id, title: collection.name, user: collection, test: (game) => members.has(key(game)) };
  });
  return [...kinds, ...mine];
}

const currentScope = () => scopes().find((item) => item.id === scope) || null;
const userScope = () => currentScope()?.user?.id;

export function selectAllShown() {
  showGrid();
  selectAll();
  byId("shelves").querySelector("[data-key]")?.focus();
}

function selectAll() {
  selection.clear();
  for (const game of shown) selection.add(key(game));
  anchor = shown[0] ? key(shown[0]) : "";
  paintSelection();
}

function choose(game, event) {
  const picked = key(game);
  if (event.shiftKey && anchor) {
    const order = shown.map(key);
    const [from, to] = [order.indexOf(anchor), order.indexOf(picked)].sort((a, b) => a - b);
    if (from >= 0 && to >= 0) {
      if (!(event.ctrlKey || event.metaKey)) selection.clear();
      order.slice(from, to + 1).forEach((item) => selection.add(item));
    }
  } else if (event.ctrlKey || event.metaKey) {
    if (selection.has(picked) && selection.size > 1) selection.delete(picked);
    else selection.add(picked);
    anchor = picked;
  } else {
    selection.clear();
    selection.add(picked);
    anchor = picked;
  }
  focus = picked;
  paintSelection();
}

function paintSelection() {
  for (const control of document.querySelectorAll(".tile[data-key], .row[data-key], [role=option][data-key]"))
    control.setAttribute("aria-selected", String(selection.has(control.dataset.key)));
  const current = library.find((game) => key(game) === focus);
  renderHeader(current, selectedGames(), busy);
  renderActivity(events, current, library);
}

function showGameView() {
  byId("grid-view").hidden = true;
  byId("game-view").hidden = false;
  byId("back-label").textContent = currentScope()?.title || "All games";
  document.querySelector("main").scrollTop = 0;
}

export const openedGame = () => (byId("game-view").hidden ? null : library.find((game) => key(game) === focus) || null);

export function showGrid() {
  const wasOpen = !byId("game-view").hidden;
  byId("game-view").hidden = true;
  byId("grid-view").hidden = false;
  if (wasOpen) [...byId("shelves").querySelectorAll("[data-key]")].find((tile) => tile.dataset.key === focus)?.focus({ preventScroll: false });
}

export function openGame(gameId) {
  const game = library.find((item) => key(item) === gameId);
  if (!game) return;
  if (scope && !currentScope()?.test(game)) setScope("");
  choose(game, {});
  showGameView();
}

function setScope(id) {
  scope = id;
  showGrid();
  renderShelf();
}

function badge(text, title) {
  const item = document.createElement("span");
  item.className = "collection-badge";
  item.textContent = text;
  item.title = title;
  return item;
}

function deckBadge() {
  const item = icon("deck", "collection-deck");
  item.removeAttribute("aria-hidden");
  item.setAttribute("role", "img");
  item.setAttribute("aria-label", "Syncs to Steam Deck");
  item.title = "Syncs to Steam Deck";
  return item;
}

function startRename(id) {
  renaming = id;
  renderShelf();
}

function nameInput(value, done) {
  const input = document.createElement("input");
  input.className = "nav-rename";
  input.value = value;
  input.maxLength = 60;
  input.setAttribute("aria-label", value ? "Collection name" : "New collection name");
  let finished = false;
  const finish = async (save) => {
    if (finished) return;
    finished = true;
    await done(save ? input.value : null);
  };
  input.onkeydown = (event) => {
    event.stopPropagation();
    if (event.key === "Enter") finish(true);
    if (event.key === "Escape") finish(false);
  };
  input.onblur = () => finish(!!input.value.trim() && input.value !== value);
  input.onclick = (event) => event.stopPropagation();
  input.ondblclick = (event) => event.stopPropagation();
  queueMicrotask(() => {
    input.focus();
    input.select();
  });
  return input;
}

function navRow(item, count) {
  const row = shell("nav:" + item.id, () => {
    const button = document.createElement("div");
    button.className = "nav-row";
    button.tabIndex = 0;
    button.setAttribute("role", "button");
    const title = document.createElement("span");
    title.className = "nav-title";
    const badges = document.createElement("span");
    badges.className = "collection-badges";
    const number = document.createElement("span");
    number.className = "nav-count";
    button.append(icon(item.user ? "collections" : item.id === "steam" ? "steam" : "game", "nav-icon"), title, badges, number);
    button.onclick = () => {
      if (!button.querySelector(".nav-rename")) setScope(item.id);
    };
    if (!item.user) {
      button.title = KIND_HINT;
    }
    if (item.user) {
      button.onkeydown = (event) => {
        if (event.target !== button) return;
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          setScope(item.id);
        } else if (event.key === "F2") {
          event.preventDefault();
          startRename(item.id);
        } else if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
          event.preventDefault();
          openCollectionMenu(item.id, null, button, () => startRename(item.id));
        }
      };
      button.oncontextmenu = (event) => openCollectionMenu(item.id, event, button, () => startRename(item.id));
      title.ondblclick = (event) => {
        event.stopPropagation();
        startRename(item.id);
      };
      button.draggable = true;
      button.addEventListener("dragstart", (event) => {
        if (event.target !== button) return;
        event.dataTransfer.setData("application/x-fit-collection", item.id);
        event.dataTransfer.effectAllowed = "move";
      });
      button.addEventListener("dragover", (event) => {
        if (!event.dataTransfer.types.includes("application/x-fit-collection")) return;
        event.preventDefault();
        button.classList.add("drop-before");
      });
      button.addEventListener("dragleave", () => button.classList.remove("drop-before"));
      button.addEventListener("drop", (event) => {
        const moved = event.dataTransfer.getData("application/x-fit-collection");
        button.classList.remove("drop-before");
        if (!moved) return;
        event.preventDefault();
        event.stopPropagation();
        moveCollection(moved, item.id);
      });
      makeDropTarget(button, item.id);
    } else {
      button.onkeydown = (event) => {
        if (event.target === button && (event.key === "Enter" || event.key === " ")) {
          event.preventDefault();
          setScope(item.id);
        }
      };
    }
    return { button, title, badges, number };
  });
  if (renaming === item.id && item.user) {
    if (!row.title.querySelector(".nav-rename"))
      row.title.replaceChildren(
        nameInput(item.title, async (name) => {
          renaming = "";
          if (name != null) await renameCollection(item.id, name);
          row.title.textContent = item.title;
          renderShelf();
          row.button.focus();
        }),
      );
  } else row.title.textContent = item.title;
  row.number.textContent = String(count);
  row.button.toggleAttribute("aria-current", scope === item.id);
  row.button.dataset.collection = item.id;
  const user = item.user;
  row.badges.replaceChildren(
    ...(user
      ? [user.syncPc ? badge("PC", "Synced to Steam on this PC") : null, user.syncDeck ? deckBadge() : null].filter(Boolean)
      : []),
  );
  return row.button;
}

function collectionsHeading() {
  return shell("nav-heading", () => {
    const head = document.createElement("div");
    head.className = "index-section";
    const label = document.createElement("span");
    label.textContent = "Collections";
    head.append(label);
    return head;
  });
}

function newCollectionRow() {
  const row = shell("nav-new", () => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "nav-row nav-new";
    const title = document.createElement("span");
    title.className = "nav-title";
    button.append(title);
    button.onclick = () => {
      if (!naming) startNaming([]);
    };
    return { button, title };
  });
  if (naming) {
    if (!row.title.querySelector(".nav-rename"))
      row.title.replaceChildren(
        nameInput("", async (name) => {
          const keys = naming?.keys || [];
          naming = null;
          if (name != null && name.trim()) await createCollection(name, keys);
          renderShelf();
        }),
      );
  } else row.title.textContent = "+ New collection";
  row.button.setAttribute("aria-label", naming ? "New collection" : "New collection");
  return row.button;
}

function startNaming(keys) {
  naming = { keys };
  if (document.body.classList.contains("collapsed")) byId("collapse").click();
  renderShelf();
}
document.addEventListener("fit:new-collection", (event) => startNaming(event.detail || []));

function badges(game) {
  const list = badgeStack(game, { deckEnabled: !!settings().deckEnabled });
  const width = Number(settings().coverSize) || 150;
  const layout = stackLayout(list.length, { height: width * 1.5 * (game.cover ? 1 : 0.5) });
  const stack = document.createElement("span");
  stack.className = "badge-stack";
  stack.dataset.state = statusState(game);
  stack.title = badgeLegend(list);
  if (!list.length) {
    const ready = document.createElement("span");
    ready.className = "cover-badge ready-everywhere";
    ready.setAttribute("role", "img");
    ready.setAttribute("aria-label", READY_EVERYWHERE);
    const label = document.createElement("span");
    label.className = "badge-label";
    label.textContent = "Ready";
    ready.title = READY_EVERYWHERE;
    ready.append(glyph("check"), label);
    stack.append(ready);
    return stack;
  }
  for (const item of list.slice(0, layout.shown)) {
    const badge = document.createElement("span");
    badge.className = "cover-badge";
    badge.dataset.tone = item.tone;
    badge.title = item.label;
    badge.setAttribute("role", "img");
    badge.setAttribute("aria-label", item.label);
    const label = document.createElement("span");
    label.className = "badge-label";
    label.textContent = item.short || item.label;
    badge.append(glyph(item.id), label);
    stack.append(badge);
  }
  if (layout.more) {
    const more = document.createElement("span");
    more.className = "cover-badge more";
    more.textContent = "+" + layout.more;
    more.title = list.slice(layout.shown).map((item) => item.label).join(", ");
    stack.append(more);
  }
  return stack;
}

const search = byId("home-search");
search.oninput = () => {
  if (byId("grid-view").hidden) showGrid();
  renderShelf();
};
search.onkeydown = (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    if (search.value) {
      search.value = "";
      renderShelf();
    } else search.blur();
  } else if (event.key === "ArrowDown" && shown[0] && byId("search-results").hidden) {
    event.preventDefault();
    showGrid();
    byId("shelves").querySelector("[data-key]")?.focus();
  }
};

function grid() {
  return shell("grid", () => {
    const list = document.createElement("ul");
    list.className = "grid";
    list.setAttribute("role", "listbox");
    list.setAttribute("aria-multiselectable", "true");
    return list;
  });
}

function renderShelf() {
  used = new Set();
  const all = scopes();
  const active = currentScope();
  if (scope && !active) scope = "";
  const result = gridView(library, { query: search.value, sort: settings().sort || "name", inCollection: active ? active.test : () => true, order: active?.user ? (list) => orderedIn(list, active.user, key) : null });
  shown = result.games;
  const keys = new Set(shown.map(key));
  for (const item of [...selection]) if (!keys.has(item) && byId("game-view").hidden) selection.delete(item);
  if (!library.some((game) => key(game) === focus)) focus = shown[0] ? key(shown[0]) : "";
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
  home.number.textContent = String(library.length);
  home.button.toggleAttribute("aria-current", !scope);
  const kinds = all.filter((item) => !item.user).filter((item) => library.some(item.test));
  const mine = all.filter((item) => item.user);
  reconcile(byId("game-index"), [
    home.button,
    ...kinds.map((item) => navRow(item, library.filter(item.test).length)),
    collectionsHeading(),
    ...mine.map((item) => navRow(item, library.filter(item.test).length)),
    newCollectionRow(),
  ]);
  byId("grid-view").dataset.collection = active?.user ? active.id : "";
  const banner = byId("attention-banner");
  banner.hidden = !result.attention;
  byId("attention-text").textContent = attentionText(result.attention);
  const empty = byId("home-empty");
  empty.hidden = !result.empty || busy;
  if (result.empty) {
    empty.querySelector("strong").textContent = result.empty.title;
    empty.querySelector("span").textContent = result.empty.hint;
  }
  const focusKey = document.activeElement?.dataset.key;
  const list = grid();
  list.setAttribute("aria-label", active?.title || "All games");
  const focused = document.activeElement?.closest?.("#shelves [data-key]")?.dataset.key;
  reconcile(list, shown.map((game) => cached("grid", game, tileFor)));
  if (focused && !document.activeElement?.closest?.("#shelves [data-key]")) [...list.querySelectorAll("[data-key]")].find((tile) => tile.dataset.key === focused)?.focus({ preventScroll: true });
  reconcile(byId("shelves"), shown.length ? [list] : []);
  prune();
  if (focusKey) [...list.querySelectorAll("[data-key]")].find((button) => button.dataset.key === focusKey)?.focus({ preventScroll: true });
  byId("empty").hidden = library.length > 0 || !busy;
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
byId("fix-all").onclick = () => import("./fix-all.js").then((module) => module.openFixAll());
document.addEventListener("keydown", (event) => {
  if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "a") return;
  if (event.target.closest?.("input, textarea, dialog")) return;
  event.preventDefault();
  selectAll();
});

onCollections(() => renderShelf());
let loadedFor = "";

onSettingsChange(() => renderShelf());

let painted = {};

const PLACE = "fit.resumePlace";

// Remembers where you were so Fit reopens there after Restart to update.
function savePlace() {
  const settings = document.getElementById("settings-dialog");
  const panel = settings?.open ? settings.querySelector(".settings-nav [aria-current]")?.dataset.panel : null;
  localStorage.setItem(PLACE, JSON.stringify({ scope, game: openedGame() ? key(openedGame()) : null, panel }));
}

window.addEventListener("fit:before-update", savePlace);

let resume = (() => {
  try { return JSON.parse(localStorage.getItem(PLACE)); } catch { return null; } finally { localStorage.removeItem(PLACE); }
})();
export const resumedPanel = () => resume?.panel || null;

function restorePlace() {
  if (!resume || !library.length) return;
  const { scope: saved, game } = resume;
  resume = resume.panel ? { panel: resume.panel } : null;
  if (saved && scopes().some((item) => item.id === saved)) setScope(saved);
  if (game) openGame(game);
}

export function renderLibrary(games, working, log, progress) {
  const same = painted.games === games && painted.log === log && painted.progress === progress && painted.working === working;
  if (same) return;
  library = games;
  events = log;
  busy = working;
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
  if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
  const tile = event.target.closest?.(".grid .tile");
  if (!tile) return;
  const tiles = [...tile.closest(".grid").querySelectorAll(".tile")];
  const next = gridStep(tiles.map((item) => item.getBoundingClientRect()), tiles.indexOf(tile), event.key);
  if (next === tiles.indexOf(tile)) return;
  event.preventDefault();
  tiles[next].focus();
});
