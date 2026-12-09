import { PAGES } from "./settings-model.js";

/** @typedef {{ id: string, kind: string, label: string, keywords?: string, page?: string, key?: string }} PaletteItem */

/** @param {string} query @param {unknown} text */
export function fuzzyScore(query, text) {
  const needle = query.trim().toLowerCase();
  const hay = String(text).toLowerCase();
  if (!needle) return 0;
  let score = 0;
  let from = 0;
  let last = -2;
  for (const char of needle) {
    if (char === " ") continue;
    const index = hay.indexOf(char, from);
    if (index < 0) return -1;
    const wordStart = index === 0 || /[\s\-_:·&.]/.test(hay[index - 1]);
    score += 1 + (index === last + 1 ? 4 : 0) + (wordStart ? 3 : 0) - Math.min(index - from, 6) * 0.1;
    last = index;
    from = index + 1;
  }
  if (hay.startsWith(needle)) score += 10;
  else if (hay.includes(needle)) score += 5;
  return score - hay.length * 0.01;
}

/** @template {PaletteItem} T @param {string} query @param {T[]} items @param {number} [limit] @returns {T[]} */
export function rankItems(query, items, limit = 50) {
  if (!query.trim()) return items.filter((item) => item.kind === "action").concat(items.filter((item) => item.kind !== "action")).slice(0, limit);
  return items
    .map((item) => ({ item, score: Math.max(fuzzyScore(query, item.label), fuzzyScore(query, item.keywords || "") - 2) }))
    .filter((entry) => entry.score >= 0)
    .sort((a, b) => b.score - a.score || a.item.label.localeCompare(b.item.label))
    .slice(0, limit)
    .map((entry) => entry.item);
}

export const SETTINGS_SECTIONS = PAGES.map(([id, name, keywords]) => [id, name, keywords]);

export function actionItems() {
  return [
    { id: "deck-sync", kind: "action", label: "Update the Deck now", keywords: "sync steam deck" },
    { id: "fix-all", kind: "action", label: "Fix all", keywords: "needs attention repair covers regenerate artwork" },
      { id: "scan", kind: "action", label: "Scan the games folder", keywords: "rescan refresh library" },
    { id: "activity", kind: "action", label: "Recent activity", keywords: "history log events notifications" },
    { id: "troubleshoot", kind: "action", label: "Troubleshoot", keywords: "setup checklist first run onboarding problem fix doctor" },
  { id: "report", kind: "action", label: "Report a problem", keywords: "bug issue github feedback" },
    { id: "select-all", kind: "action", label: "Select all games shown", keywords: "bulk ctrl+a" },
    { id: "new-collection", kind: "action", label: "New collection", keywords: "collections group create" },
    ...SETTINGS_SECTIONS.map(([panel, name, keywords]) => ({ id: "settings:" + panel, kind: "action", label: "Settings: " + name, keywords: "settings preferences " + keywords })),
  ];
}

/** @param {{ name: string, page: string, pageName: string, description: string }[]} entries @returns {PaletteItem[]} */
export const settingItems = (entries) =>
  entries.map((entry) => ({ id: "setting:" + entry.name, kind: "setting", label: entry.name, page: entry.page, keywords: "setting " + entry.pageName + " " + entry.description }));

export const GAME_ACTIONS = [
  ["add-steam", "Add to Steam"],
  ["add-vibepollo", "Stream to TV & Deck"],
  ["test", "Test launch"],
  ["artwork", "Manage artwork…"],
  ["explorer", "Open in File Explorer"],
  ["copy", "Copy path"],
  ["rename", "Rename…"],
  ["executable", "Select executable…"],
  ["admin", "Remove administrator flag"],
  ["remove-steam", "Remove from Steam"],
  ["remove-vibepollo", "Stop streaming"],
  ["remove-both", "Remove from Steam and streaming"],
  ["deck-sync", "Sync to Steam Deck on or off"],
  ["uninstall", "Uninstall…"],
];

/** @param {import("./bindings").Game | null | undefined} game @returns {PaletteItem[]} */
export function gameActionItems(game) {
  if (!game) return [];
  const local = game.app_id == null;
  /** @type {Record<string, boolean>} */
  const only = { "add-steam": local && game.shortcut_id == null, rename: local, executable: local, uninstall: local, "remove-steam": local && game.shortcut_id != null, "remove-vibepollo": game.vibepollo === "added", "remove-both": local && game.shortcut_id != null && game.vibepollo === "added", "add-vibepollo": !game.vibepollo };
  return GAME_ACTIONS.filter(([id]) => only[id] !== false).map(([id, label]) => ({ id: "game-action:" + id, kind: "action", label: game.name + ": " + label, keywords: "this game " + label }));
}

export const CARD_ACTIONS = [
  { id: "card:deck-test", kind: "action", label: "Steam Deck: Test connection", keywords: "ssh deck ping" },
  { id: "card:deck-last", kind: "action", label: "Steam Deck: Last sync", keywords: "deck run steps" },
  { id: "card:vibepollo-sign-out", kind: "action", label: "Vibepollo: Sign out", keywords: "streaming account" },
  { id: "card:sgdb-remove", kind: "action", label: "SteamGridDB: Remove key", keywords: "artwork api key" },
];
