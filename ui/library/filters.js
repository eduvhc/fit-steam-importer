// The sidebar filters (All games, the two kinds, collections, renaming and new collections) and the search box.
import { byId } from "../common.js";
import { renameCollection, createCollection } from "../collections.js";
import { KIND_HINT } from "../collections-model.js";
import { openCollectionMenu } from "../collection-menu.js";
import { icon } from "../icons.js";
import { state, view, shell } from "./state.js";
import { wireCollectionDrag } from "./drag.js";

/** @param {string} text @param {string} title */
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

/** @param {string} id */
function startRename(id) {
  state.renaming = id;
  view.renderShelf();
}

/** @param {string} value @param {(name: string | null) => Promise<void>} done */
function nameInput(value, done) {
  const input = document.createElement("input");
  input.className = "nav-rename";
  input.value = value;
  input.maxLength = 60;
  input.setAttribute("aria-label", value ? "Collection name" : "New collection name");
  let finished = false;
  const finish = async (/** @type {boolean} */ save) => {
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

/** @param {{ id: string, title: string, user: import("../bindings").Collection | null, test: (game: import("../bindings").Game) => boolean }} item @param {number} count */
export function navRow(item, count) {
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
      if (!button.querySelector(".nav-rename")) view.setScope(item.id);
    };
    if (!item.user) {
      button.title = KIND_HINT;
    }
    if (item.user) {
      button.onkeydown = (event) => {
        if (event.target !== button) return;
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          view.setScope(item.id);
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
      wireCollectionDrag(button, item.id);
    } else {
      button.onkeydown = (event) => {
        if (event.target === button && (event.key === "Enter" || event.key === " ")) {
          event.preventDefault();
          view.setScope(item.id);
        }
      };
    }
    return { button, title, badges, number };
  });
  if (state.renaming === item.id && item.user) {
    if (!row.title.querySelector(".nav-rename"))
      row.title.replaceChildren(
        nameInput(item.title, async (/** @type {string | null} */ name) => {
          state.renaming = "";
          if (name != null) await renameCollection(item.id, name);
          row.title.textContent = item.title;
          view.renderShelf();
          row.button.focus();
        }),
      );
  } else row.title.textContent = item.title;
  row.number.textContent = String(count);
  row.button.toggleAttribute("aria-current", state.scope === item.id);
  row.button.dataset.collection = item.id;
  const user = item.user;
  row.badges.replaceChildren(
    ...(user
      ? [user.syncPc ? badge("PC", "Synced to Steam on this PC") : null, user.syncDeck ? deckBadge() : null].filter((node) => node !== null)
      : []),
  );
  return row.button;
}

export function collectionsHeading() {
  return shell("nav-heading", () => {
    const head = document.createElement("div");
    head.className = "index-section";
    const label = document.createElement("span");
    label.textContent = "Collections";
    head.append(label);
    return head;
  });
}

export function newCollectionRow() {
  const row = shell("nav-new", () => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "nav-row nav-new";
    const title = document.createElement("span");
    title.className = "nav-title";
    button.append(title);
    button.onclick = () => {
      if (!state.naming) startNaming([]);
    };
    return { button, title };
  });
  if (state.naming) {
    if (!row.title.querySelector(".nav-rename"))
      row.title.replaceChildren(
        nameInput("", async (/** @type {string | null} */ name) => {
          const keys = state.naming?.keys || [];
          state.naming = null;
          if (name != null && name.trim()) await createCollection(name, keys);
          view.renderShelf();
        }),
      );
  } else row.title.textContent = "+ New collection";
  row.button.setAttribute("aria-label", "New collection");
  return row.button;
}

/** @param {string[]} keys */
function startNaming(keys) {
  state.naming = { keys };
  if (document.body.classList.contains("collapsed")) byId("collapse").click();
  view.renderShelf();
}
document.addEventListener("fit:new-collection", (event) => startNaming(/** @type {CustomEvent<string[]>} */ (event).detail || []));

export const search = byId("home-search");
search.oninput = () => {
  if (byId("grid-view").hidden) view.showGrid();
  view.renderShelf();
};
search.onkeydown = (/** @type {KeyboardEvent} */ event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    if (search.value) {
      search.value = "";
      view.renderShelf();
    } else search.blur();
  } else if (event.key === "ArrowDown" && state.shown[0] && byId("search-results").hidden) {
    event.preventDefault();
    view.showGrid();
    byId("shelves").querySelector("[data-key]")?.focus();
  }
};

