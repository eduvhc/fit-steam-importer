// Title-bar search: games first, then settings. Every query word must appear in the name or its keywords.
/** @typedef {{ kind: string, label: string, keywords?: string, key?: string, page?: string, detail?: string }} Item */

/** @param {string} query @param {string} label @param {string} [keywords] */
function score(query, label, keywords = "") {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const name = label.toLowerCase();
  const all = name + " " + keywords.toLowerCase();
  if (!words.length || !words.every((word) => all.includes(word))) return -1;
  const whole = words.join(" ");
  if (name.startsWith(whole)) return 3;
  if (name.split(/[\s\-·:&]+/).some((part) => part.startsWith(words[0]))) return 2;
  return name.includes(words[0]) ? 1 : 0;
}

/** @param {string} query @param {Item[]} items @param {number} limit */
function rank(query, items, limit) {
  return items
    .map((item) => ({ item, score: score(query, item.label, item.keywords) }))
    .filter((entry) => entry.score >= 0)
    .sort((a, b) => b.score - a.score || a.item.label.localeCompare(b.item.label))
    .slice(0, limit)
    .map((entry) => entry.item);
}

/** games: [{ key, name }]; settings: searchIndex() entries. Returns [{ title, items }] with empty groups left out. */
/**
 * @param {string} query
 * @param {{ key: string, name: string }[]} games
 * @param {{ name: string, page: string, pageName: string, description: string }[]} settings
 * @param {{ games?: number, settings?: number }} [limits]
 * @returns {{ title: string, items: Item[] }[]}
 */
export function searchGroups(query, games, settings, { games: gameLimit = 5, settings: settingLimit = 5 } = {}) {
  if (!query.trim()) return [];
  const gameItems = rank(query, games.map((game) => ({ kind: "game", key: game.key, label: game.name })), gameLimit);
  const settingItems = rank(query, settings.map((entry) => ({ kind: "setting", label: entry.name, page: entry.page, detail: entry.pageName, keywords: entry.pageName + " " + entry.description })), settingLimit);
  return [
    { title: "Games", items: gameItems },
    { title: "Settings", items: settingItems },
  ].filter((group) => group.items.length);
}

/** @param {{ items: Item[] }[]} groups */
export const flatResults = (groups) => groups.flatMap((group) => group.items);

/** @param {number} active @param {number} count @param {number} step */
export function moveActive(active, count, step) {
  if (!count) return -1;
  if (active < 0) return step > 0 ? 0 : count - 1;
  return Math.max(0, Math.min(count - 1, active + step));
}
