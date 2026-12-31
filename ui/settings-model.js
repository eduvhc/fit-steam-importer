export const PAGES = [
  ["overview", "Overview", "status setup connected common appearance theme light dark system"],
  ["library", "Library", "games folder scan sort cover size artwork steamgriddb key covers launch test uninstall"],
  ["streaming", "Streaming", "vibepollo moonlight devices clients sign in web ui cover sync"],
  ["deck", "Steam Deck", "deck ssh address sync stream resolution collections remove"],
  ["about", "About & logs", "version updates log files history setup checklist credits"],
];

/** @type {Record<string, string>} */
export const LEGACY_PAGES = {
  general: "overview",
  integrations: "overview",
  clients: "streaming",
  artwork: "library",
  covers: "library",
  launch: "library",
  advanced: "library",
  activity: "about",
};

/** @param {string} name */
export const resolvePage = (name) => {
  const page = LEGACY_PAGES[name] || name;
  return PAGES.some(([id]) => id === page) ? page : "overview";
};

/** @type {Record<string, [string, string]>} */
export const DEEP_LINKS = {
  "deck-settings": ["deck", '[data-setting="deckEnabled"]'],
  "deck-chip": ["deck", "#deck-card"],
  "fix-all": ["library", "#open-fix-all"],
  "sgdb-key": ["library", "#sgdb-key"],
  "deck-setup": ["deck", '[data-setting="deckHost"]'],
  "games-folder": ["library", "#root"],
  devices: ["streaming", "#clients-list"],
};

export const STATUS = {
  good: { label: "Connected", tone: "good" },
  warn: { label: "Needs attention", tone: "warn" },
  off: { label: "Off", tone: "off" },
};

/** @param {{ ok?: boolean, optional?: boolean, off?: boolean }} row */
export function statusOf(row) {
  if (row.ok) return STATUS.good;
  if (row.optional && row.off) return STATUS.off;
  return STATUS.warn;
}

/** @param {unknown} text */
const words = (text) => String(text).toLowerCase().normalize("NFKD").replace(/[̀-ͯ]/g, "");

/**
 * @template {{ name: string, description?: string, pageName?: string, page?: string, key?: string }} E
 * @param {string} query @param {E[]} entries @param {number} [limit]
 * @returns {E[]}
 */
export function searchSettings(query, entries, limit = 30) {
  const terms = words(query).split(/\s+/).filter(Boolean);
  if (!terms.length) return [];
  const seen = new Set();
  return entries
    .map((entry, order) => {
      const name = words(entry.name);
      const text = name + " " + words(entry.description || "") + " " + words(entry.pageName || "");
      if (!terms.every((term) => text.includes(term))) return null;
      const inName = terms.filter((term) => name.includes(term)).length;
      const score = inName * 10 + (name.startsWith(terms[0]) ? 5 : 0) - (entry.page === "overview" ? 3 : 0);
      return { entry, score, order };
    })
    .filter((hit) => hit !== null)
    .sort((a, b) => b.score - a.score || a.order - b.order)
    .map(({ entry }) => entry)
    .filter((entry) => {
      const key = entry.key || entry.page + "|" + entry.name;
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    })
    .slice(0, limit);
}
