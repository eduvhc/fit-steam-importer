import { rankItems, actionItems, settingItems, gameActionItems, CARD_ACTIONS } from "./palette-model.js";
import { searchIndex } from "./settings.js";
import { invoke, byId, gameKey } from "./common.js";
import { store, startJob } from "./live.js";
import { toast } from "./activity.js";

const dialog = byId("palette-dialog");
const input = byId("palette-input");
const list = byId("palette-list");
/** @typedef {import("./palette-model.js").PaletteItem} PaletteItem */
/** @type {PaletteItem[]} */
let shown = [];
let active = 0;
/** @type {import("./bindings").Game | null} */
let openGame = null;

/** @type {Record<string, () => Promise<unknown> | unknown>} */
const RUN = {
  "deck-sync": async () => {
    await invoke("deck_sync", { remove: false });
    (await import("./deck-run.js")).openLastRun();
  },
  "fix-all": async () => (await import("./fix-all.js")).openFixAll(),
  scan: () => startJob("scan"),
  activity: async () => (await import("./activity.js")).openDrawer(),
  troubleshoot: async () => (await import("./support.js")).openTroubleshoot(),
  report: async () => (await import("./support.js")).openReport({ error: "" }),
  "select-all": async () => (await import("./library.js")).selectAllShown(),
  "new-collection": async () => document.dispatchEvent(new CustomEvent("fit:new-collection", { detail: [] })),
};

function items() {
  const games = store.get().games.map((game) => ({ id: "game:" + gameKey(game), kind: "game", label: game.name, key: gameKey(game), keywords: game.folder || "" }));
  return [...gameActionItems(openGame), ...actionItems(), ...CARD_ACTIONS, ...games, ...settingItems(searchIndex())];
}

/** @param {PaletteItem} item @param {number} index */
function option(item, index) {
  const row = document.createElement("li");
  row.id = "palette-option-" + index;
  row.className = "palette-option";
  row.setAttribute("role", "option");
  row.setAttribute("aria-selected", String(index === active));
  const label = document.createElement("span");
  label.className = "palette-label";
  label.textContent = item.label;
  const kind = document.createElement("span");
  kind.className = "palette-kind";
  kind.textContent = item.kind === "game" ? "Game" : item.kind === "setting" ? "Setting" : "Action";
  row.append(label, kind);
  row.onmousemove = () => {
    if (active !== index) select(index);
  };
  row.onclick = () => choose(item);
  return row;
}

/** @param {number} index */
function select(index) {
  active = Math.max(0, Math.min(index, shown.length - 1));
  for (const [position, row] of [...list.children].entries()) row.setAttribute("aria-selected", String(position === active));
  input.setAttribute("aria-activedescendant", shown.length ? "palette-option-" + active : "");
  list.children[active]?.scrollIntoView({ block: "nearest" });
}

function paint() {
  shown = rankItems(input.value, items(), 60);
  active = 0;
  list.replaceChildren(...shown.map(option));
  byId("palette-empty").hidden = shown.length > 0;
  select(0);
}

/** @param {PaletteItem | undefined} item */
async function choose(item) {
  if (!item) return;
  dialog.close();
  try {
    if (item.kind === "game") return (await import("./library.js")).openGame(item.key ?? "");
    if (item.kind === "setting") return (await import("./settings.js")).openSettingByName(item.label);
    if (item.id.startsWith("game-action:")) return (await import("./game-menu.js")).runGameAction(item.id.slice(12), openGame ? [openGame] : []);
    if (item.id.startsWith("card:")) return (await import("./settings.js")).runCardAction(item.id.slice(5));
    if (item.id.startsWith("settings:")) return (await import("./settings.js")).openSettings(item.id.slice(9));
    await RUN[item.id]();
  } catch (error) {
    toast(String(error), "bad");
  }
}

export function openPalette() {
  if (dialog.open) return;
  openGame = null;
  input.value = "";
  dialog.showModal();
  paint();
  input.focus();
  import("./library.js").then((module) => {
    openGame = module.openedGame();
    if (openGame && dialog.open) paint();
  });
}

input.addEventListener("input", paint);
input.addEventListener("keydown", (/** @type {KeyboardEvent} */ event) => {
  if (event.key === "ArrowDown") select(active + 1);
  else if (event.key === "ArrowUp") select(active - 1);
  else if (event.key === "PageDown") select(active + 8);
  else if (event.key === "PageUp") select(active - 8);
  else if (event.key === "Home" && event.ctrlKey) select(0);
  else if (event.key === "End" && event.ctrlKey) select(shown.length - 1);
  else if (event.key === "Enter") choose(shown[active]);
  else return;
  event.preventDefault();
});
document.addEventListener("keydown", (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    if (dialog.open) dialog.close();
    else if (!document.querySelector("dialog[open]")) openPalette();
  }
});
for (const id of ["open-palette", "search-compact"])
  document.getElementById(id)?.addEventListener("click", (event) => {
    event.preventDefault();
    openPalette();
  });
