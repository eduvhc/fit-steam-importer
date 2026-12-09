// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
export const PAGES = [
  ["overview", "Overview", "status setup connected common"],
  ["library", "Library", "games folder scan sort cover size artwork steamgriddb key covers launch test uninstall"],
  ["streaming", "Streaming", "vibepollo moonlight devices clients sign in web ui cover sync"],
  ["deck", "Steam Deck", "deck ssh address sync stream resolution collections remove"],
  ["about", "About & logs", "version updates log files history setup checklist credits"],
];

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

export const resolvePage = (name) => {
  const page = LEGACY_PAGES[name] || name;
  return PAGES.some(([id]) => id === page) ? page : "overview";
};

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

export function statusOf(row) {
  if (row.ok) return STATUS.good;
  if (row.optional && row.off) return STATUS.off;
  return STATUS.warn;
}

const words = (text) => String(text).toLowerCase().normalize("NFKD").replace(/[̀-ͯ]/g, "");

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
    .filter(Boolean)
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
