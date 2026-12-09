// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { toast, undoToast } from "./activity.js";
import { withVibepollo } from "./account.js";
import { settings } from "./settings.js";
import { openArtwork } from "./artwork.js";
import { collectionsView, removeFrom, toggleIn } from "./collections.js";
import { checklist } from "./collections-model.js";
import { invoke, gameKey } from "./common.js";
import { store, waitIdle } from "./live.js";

const menu = document.getElementById("game-menu");
let context;
let busy = false;
export const setBusy = (value) => (busy = value);
let menuCollection;
export const setMenuCollection = (id) => (menuCollection = id);
const excludedKeys = () => settings().deckExcludedGames || [];

export async function setDeck(games, include, offer = true) {
  for (const game of games) await store.optimistic(gameKey(game), { deck_excluded: !include }, () => invoke("deck_exclude", { title: null, key: gameKey(game), exclude: !include }));
  const { loadSettings } = await import("./settings.js");
  await loadSettings();
  const text = (games.length === 1 ? games[0].name : games.length + " games") + (include ? " · goes on the Deck with the next update" : " · leaves the Deck with the next update");
  if (offer) undoToast(text, () => setDeck(games, !include, false));
  else toast(text);
}

function showCollectionItems(games) {
  const deckable = settings().deckEnabled && games.some((game) => game.vibepollo);
  const excluded = games.every((game) => excludedKeys().includes(gameKey(game)));
  item("deck-sync").hidden = !deckable;
  item("deck-sync").textContent = excluded ? "Sync to Steam Deck" : "Don\u2019t sync to Deck";
  item("deck-sync").dataset.include = String(excluded);
  const current = collectionsView().collections.find((entry) => entry.id === menuCollection);
  item("collection-remove").hidden = !current;
  item("collection-remove").textContent = current ? "Remove from " + current.name : "";
  const keys = games.map(gameKey);
  const toggle = item("collection-open");
  toggle.setAttribute("aria-expanded", "false");
  const extra = menu.querySelector(".collection-targets");
  extra.hidden = true;
  extra.replaceChildren(
    ...checklist(collectionsView().collections, keys).map((entry) => {
      const button = document.createElement("button");
      button.setAttribute("role", "menuitemcheckbox");
      button.setAttribute("aria-checked", entry.checked);
      button.dataset.action = "collection-toggle";
      button.dataset.collection = entry.id;
      button.textContent = entry.name;
      return button;
    }),
    Object.assign(document.createElement("button"), { textContent: "New collection…" }),
  );
  extra.lastChild.setAttribute("role", "menuitem");
  extra.lastChild.dataset.action = "collection-new";
}

const steamApplies = (game, add) =>
  game.app_id == null &&
  (add ? game.shortcut_id == null && game.store_id != null : game.shortcut_id != null);
const vibepolloApplies = (game, add) =>
  add ? !game.vibepollo && (game.app_id != null || !!game.target) : game.vibepollo === "added";

export function offered(games, add) {
  const steam = games.some((game) => steamApplies(game, add));
  const vibepollo = games.some((game) => vibepolloApplies(game, add));
  return [steam && "steam", vibepollo && "vibepollo", steam && vibepollo && "both"].filter(Boolean);
}

export function preferred(games, add) {
  const options = offered(games, add);
  return options.includes("both") ? "both" : options[0];
}

function affected(games, add, target) {
  return games.filter(
    (game) =>
      (target !== "vibepollo" && steamApplies(game, add)) ||
      (target !== "steam" && vibepolloApplies(game, add)),
  );
}

const removedFrom = { steam: "Removed from Steam", vibepollo: "Stopped streaming", both: "Removed from Steam and streaming" };

export async function runBulk(add, target, games) {
  if (!target || busy) return;
  const chosen = affected(games, add, target);
  if (!chosen.length) return;
  try {
    await withVibepollo(() =>
      invoke("library_bulk_job", {
        add,
        target,
        keys: chosen.map(gameKey),
        restart: settings().restartIdleSteam,
      }),
    );
    if (!add) offerUndo(chosen, target);
  } catch (error) {
    toast(String(error), "bad");
  }
}

function closeMenu(restoreFocus = false) {
  menu.hidden = true;
  if (restoreFocus && context?.anchor.isConnected) context.anchor.focus();
  context = null;
}

async function copyPath(game) {
  const path = game.target || game.folder;
  await navigator.clipboard.writeText(path);
  toast("Copied " + path);
}

async function rescan() {
  await invoke("library_job", { root: settings().gamesFolder, action: "scan", restart: false });
}

async function chooseExecutable(game) {
  const selected = await invoke("plugin:dialog|open", {
    options: {
      title: "Select an executable for " + game.name,
      defaultPath: game.target || game.folder,
      filters: [{ name: "Game executables", extensions: ["exe"] }],
      directory: false,
      multiple: false,
    },
  });
  if (!selected || selected === game.target) return;
  await invoke("game_select_executable", {
    game: gameRef(game),
    selected,
    restart: settings().restartIdleSteam,
  });
  await rescan();
}

async function renameGame(game) {
  const dialog = document.getElementById("rename-dialog");
  const input = document.getElementById("rename-input");
  const restart = settings().restartIdleSteam;
  document.getElementById("rename-note").textContent =
    game.shortcut_id == null
      ? "This name will be used when importing the game."
      : restart
        ? "Updates the Steam shortcut. Steam may restart if idle."
        : "Exit Steam before saving the shortcut name.";
  dialog.returnValue = "";
  input.value = game.name;
  const closed = new Promise((resolve) => dialog.addEventListener("close", resolve, { once: true }));
  dialog.showModal();
  input.focus();
  input.select();
  await closed;
  const name = input.value.trim();
  if (dialog.returnValue !== "save" || name === game.name) return;
  await store.optimistic(gameKey(game), { name }, () => invoke("game_rename", {
    game: gameRef(game),
    name,
    restart,
  }));
  await rescan();
}

// Matches GameRef in commands/game.rs.
const gameRef = (game) => ({ folder: game.folder, target: game.target, shortcutId: game.shortcut_id ?? null });
const forGame = (command, game) => invoke(command, { game: gameRef(game) });

const manage = {
  test: (game) => forGame("game_test", game),
  admin: async (game) => {
    const message = await forGame("game_remove_admin_flag", game);
    toast(game.name + " · " + message, message.includes("all-users") ? "warn" : "neutral");
  },
  rename: renameGame,
  uninstall: (game) => import("./uninstall.js").then(({ openUninstall }) => openUninstall(game)),
  artwork: (game) => openArtwork(game),
  explorer: (game) => forGame("game_open_folder", game),
  copy: copyPath,
  executable: chooseExecutable,
};

export const runManaged = (name, game) => manage[name]?.(game);

const item = (name) => menu.querySelector(`[data-action="${name}"]`);
const transfer = ["add-steam", "add-vibepollo", "add-both", "remove-steam", "remove-vibepollo", "remove-both"];

function showTransfers(games, mode, hideUnavailable) {
  const hasLocal = games.some((game) => game.app_id == null);
  for (const name of transfer) {
    const [verb, target] = name.split("-");
    const add = verb === "add";
    const wanted = mode === null || mode === add;
    const available = !busy && offered(games, add).includes(target);
    const steamless = target !== "vibepollo" && !hasLocal;
    item(name).hidden = !wanted || steamless || (hideUnavailable && !available);
    item(name).disabled = !available;
  }
}

function place(event, anchor) {
  menu.hidden = false;
  const rect = anchor.getBoundingClientRect();
  const x = event.clientX || rect.left;
  const y = event.clientY || rect.bottom + 2;
  menu.style.left = Math.max(4, Math.min(x, innerWidth - menu.offsetWidth - 4)) + "px";
  menu.style.top = Math.max(4, Math.min(y, innerHeight - menu.offsetHeight - 4)) + "px";
  menu.querySelector("button:not([hidden]):enabled")?.focus();
}

export function showBulkMenu(event, games, mode, anchor) {
  event.preventDefault();
  event.stopPropagation();
  closeMenu();
  context = { games, anchor };
  showTransfers(games, mode, false);
  for (const name of Object.keys(manage)) item(name).hidden = true;
  showCollectionItems(games);
  place(event, anchor);
}

export async function showGameMenu(event, game, anchor) {
  event.preventDefault();
  event.stopPropagation();
  closeMenu();
  const request = { games: [game], game, anchor };
  context = request;
  let state = {};
  if (!busy && game.target) {
    try {
      state = await forGame("game_menu_state", game);
    } catch (error) {
      if (context === request) toast(String(error));
    }
  }
  if (context !== request) return;
  showTransfers([game], null, true);
  const local = game.app_id == null;
  item("test").hidden = !state.canTest;
  item("admin").hidden = !state.userAdmin && !state.machineAdmin;
  item("admin").textContent = state.userAdmin ? "Remove administrator flag" : "View all-users administrator setting…";
  item("rename").hidden = busy || !local;
  item("uninstall").hidden = busy || !local;
  item("executable").hidden = busy || !local;
  item("artwork").hidden = game.app_id == null && game.shortcut_id == null;
  item("explorer").hidden = false;
  item("copy").hidden = false;
  item("executable").textContent = game.target ? "Select another executable…" : "Select executable…";
  item("copy").textContent = game.target ? "Copy path" : "Copy folder path";
  showCollectionItems([game]);
  place(event, anchor);
}

menu.addEventListener("click", async (event) => {
  const button = event.target.closest("button");
  const name = button?.dataset.action;
  if (!name || !context) return;
  if (name === "collection-open") {
    const open = button.getAttribute("aria-expanded") !== "true";
    button.setAttribute("aria-expanded", String(open));
    menu.querySelector(".collection-targets").hidden = !open;
    if (open) menu.querySelector(".collection-targets button")?.focus();
    return;
  }
  const { games } = context;
  closeMenu(true);
  return runGameAction(name, games, button);
});

export async function runGameAction(name, games, button = null) {
  const game = games[0];
  const keys = games.map(gameKey);
  if (name === "deck-sync") {
    const include = button ? button.dataset.include === "true" : games.every((entry) => excludedKeys().includes(gameKey(entry)));
    return setDeck(games, include).catch((error) => toast(String(error), "bad"));
  }
  if (name === "collection-new") return document.dispatchEvent(new CustomEvent("fit:new-collection", { detail: keys }));
  if (name === "collection-toggle") return toggleIn(button.dataset.collection, keys, button.getAttribute("aria-checked"));
  if (name === "collection-remove") return removeFrom(menuCollection, keys);
  if (transfer.includes(name)) {
    const [verb, target] = name.split("-");
    await runBulk(verb === "add", target, games);
    return;
  }
  try {
    await manage[name]?.(game);
  } catch (error) {
    const message = game.name + " · " + String(error);
    toast(message, "bad");
    await invoke("activity_record", { message });
  }
}
menu.addEventListener("keydown", (event) => {
  const items = [...menu.querySelectorAll("button:not([hidden]):enabled")].filter((button) => button.getClientRects().length);
  let index = items.indexOf(document.activeElement);
  switch (event.key) {
    case "Escape":
      closeMenu(true);
      break;
    case "Tab":
      closeMenu(true);
      return;
    case "ArrowDown":
      index++;
      break;
    case "ArrowUp":
      index--;
      break;
    case "ArrowRight":
      if (document.activeElement?.matches(".submenu-toggle[aria-expanded='false']")) document.activeElement.click();
      return event.preventDefault();
    case "ArrowLeft": {
      const toggle = menu.querySelector(".submenu-toggle");
      if (toggle?.getAttribute("aria-expanded") === "true") {
        toggle.click();
        toggle.focus();
      }
      return event.preventDefault();
    }
    case "Home":
      index = 0;
      break;
    case "End":
      index = items.length - 1;
      break;
    default:
      return;
  }
  event.preventDefault();
  if (!menu.hidden && items.length) items[(index + items.length) % items.length].focus();
});
document.addEventListener("pointerdown", (event) => {
  if (!menu.contains(event.target)) closeMenu();
});
window.addEventListener("blur", () => closeMenu());
window.addEventListener("resize", () => closeMenu());

async function offerUndo(games, target) {
  const state = await waitIdle();
  if (!state.undo) return;
  const id = state.undo;
  const who = games.length === 1 ? games[0].name : games.length + " games";
  undoToast(who + " · " + removedFrom[target], () => invoke("library_undo_removal", { id, restart: !!settings().restartIdleSteam }));
}

const REMOVE_LABELS = { "remove-steam": "Remove from Steam", "remove-vibepollo": "Stop streaming", "remove-both": "Remove from Steam and streaming", "deck-sync": "Don’t sync to Deck", uninstall: "Uninstall…" };

export function removeChoices(games, { deckEnabled = false, excluded = [], idle = true } = {}) {
  const choices = idle ? offered(games, false).map((target) => "remove-" + target) : [];
  if (deckEnabled && games.some((game) => game.vibepollo) && !games.every((game) => excluded.includes(gameKey(game)))) choices.push("deck-sync");
  if (idle && games.length === 1 && games[0].app_id == null) choices.push("uninstall");
  return choices.map((id) => ({ id, label: REMOVE_LABELS[id] }));
}

export function openRemove(games) {
  const dialog = document.getElementById("remove-dialog");
  const choices = removeChoices(games, { deckEnabled: !!settings().deckEnabled, excluded: excludedKeys(), idle: !busy });
  document.getElementById("remove-heading").textContent = "Remove " + (games.length === 1 ? games[0].name : games.length + " games");
  document.getElementById("remove-choices").replaceChildren(
    ...choices.map((choice) => {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = choice.label;
      button.className = choice.id === "deck-sync" ? "" : "danger";
      button.dataset.include = "false";
      button.onclick = () => {
        dialog.close();
        runGameAction(choice.id, games, button);
      };
      return button;
    }),
  );
  dialog.showModal();
  dialog.querySelector("#remove-choices button")?.focus();
}
