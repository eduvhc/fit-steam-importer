// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
// The cover grid: one tile per game with its cover, name and badges, and arrow-key movement.
import { showGameMenu, showBulkMenu, setMenuCollection } from "../game-menu.js";
import { settings } from "../settings.js";
import { glyph, coverState, summary } from "../status.js";
import { badgeStack, stackLayout, statusState, badgeLegend, gridStep, READY_EVERYWHERE, STATUS_LABELS } from "../home-model.js";
import { removeFrom } from "../collections.js";
import { blankCovers } from "../fix-all.js";
import { state, selection, key, view, shell, userScope, selectedGames } from "./state.js";
import { choose, selectAll } from "./selection.js";
import { wireTileDrag } from "./drag.js";
import { setScene } from "./cover.js";

function describe(game) {
  return (game.app_id == null ? "Non-Steam game" : "Steam game") + " · " + STATUS_LABELS[statusState(game)] + " · " + summary(game);
}

function wire(button, game) {
  button.dataset.key = key(game);
  button.setAttribute("aria-selected", String(selection.has(key(game))));
  button.onclick = (event) => {
    choose(game, event);
    if (!(event.ctrlKey || event.metaKey || event.shiftKey)) view.showGameView();
  };
  button.oncontextmenu = (event) => {
    if (!selection.has(key(game))) choose(game, {});
    setMenuCollection(userScope());
    const chosen = selectedGames();
    if (chosen.length > 1) showBulkMenu(event, chosen, null, button);
    else showGameMenu(event, game, button, state.busy);
  };
  wireTileDrag(button, game);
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
  setScene(art, game.name);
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

export function tileFor(game) {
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
    image.onerror = () => { image.remove(); placeholder(art, game); };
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
  const info = document.createElement("span");
  info.className = "list-info";
  info.textContent = game.app_id != null ? "Steam" : "Non-Steam";
  info.setAttribute("aria-hidden", "true");
  button.append(art, title, info, spoken);
  wire(button, game);
  item.append(button);
  return item;
}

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

export function grid() {
  return shell("grid", () => {
    const list = document.createElement("ul");
    list.className = "grid";
    list.setAttribute("role", "listbox");
    list.setAttribute("aria-multiselectable", "true");
    return list;
  });
}

document.addEventListener("keydown", (event) => {
  if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
  const tile = event.target.closest?.(".grid .tile");
  if (!tile) return;
  const list = tile.closest(".grid");
  // Read the resolved tracks once, even when most covers are off screen.
  const columns = getComputedStyle(list).gridTemplateColumns.trim().split(/\s+/).length;
  const from = Array.prototype.indexOf.call(list.children, tile.closest("li"));
  const next = gridStep(list.children.length, columns, from, event.key);
  if (next === from) return;
  event.preventDefault();
  list.children[next].querySelector(".tile").focus();
});
