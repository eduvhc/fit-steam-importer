import { plain } from "./words.js";
/** @typedef {import("./bindings").Activity} Activity */

/** @type {Record<string, { label: string }>} */
export const AREAS = {
  game: { label: "Game" },
  deck: { label: "Steam Deck" },
  vibepollo: { label: "Vibepollo" },
  steam: { label: "Steam" },
  collections: { label: "Collections" },
  covers: { label: "Covers" },
  system: { label: "Fit" },
};

/** @type {Record<string, string>} */
const TONES = {
  "steam-added": "good",
  uninstalled: "good",
  "vibepollo-added": "good",
  "test-passed": "good",
  deck: "good",
  collections: "good",
  skipped: "warn",
  warning: "warn",
  "test-failed": "bad",
  error: "bad",
};

/** @param {Pick<Activity, "kind">} entry */
export const toneOf = (entry) => TONES[entry.kind] || "neutral";

/** @param {Pick<Activity, "kind" | "message" | "game" | "area">} entry */
export function areaOf(entry) {
  if (entry.area && AREAS[entry.area]) return entry.area;
  const message = (entry.message || "").toLowerCase();
  if (entry.game) return "game";
  if (entry.kind === "deck" || message.includes("steam deck")) return "deck";
  if (entry.kind === "collections" || message.includes("collection")) return "collections";
  if (message.includes("vibepollo")) return "vibepollo";
  if (entry.kind === "cover" || message.includes("cover")) return "covers";
  if (message.includes("steam")) return "steam";
  return "system";
}

export const RECENT_LIMIT = 15;
export const HISTORY_LIMIT = 200;

/** @param {Activity[]} entries @param {{ all?: boolean, now?: number }} [options] */
export function drawerEntries(entries, { all = false, now = Date.now() / 1000 } = {}) {
  const shown = entries.filter((entry) => entry.kind !== "info" || entry.game);
  const newest = [...shown].reverse();
  if (all) return newest.slice(0, HISTORY_LIMIT);
  const recentProblem = (/** @type {Activity} */ entry) => toneOf(entry) === "bad" && now - entry.time < 7 * 86400;
  return [...newest.filter(recentProblem), ...newest.filter((entry) => !recentProblem(entry))].slice(0, RECENT_LIMIT);
}

/** @param {Activity[]} entries @param {number | null | undefined} seen */
export function unseenProblems(entries, seen) {
  return entries.some((entry) => entry.time > (seen || 0) && toneOf(entry) === "bad");
}

export const GAME_HISTORY = 5;

/** @param {Date} date */
const startOfDay = (date) => new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime() / 1000;
const dateFormat = new Intl.DateTimeFormat(undefined, { weekday: "long", month: "short", day: "numeric" });
const exactFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
const clockFormat = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });

/** @param {number} time seconds @param {Date} [now] */
export function dayLabel(time, now = new Date()) {
  const today = startOfDay(now);
  if (time >= today) return "Today";
  if (time >= today - 86400) return "Yesterday";
  return dateFormat.format(new Date(time * 1000));
}

/** @param {Activity[]} entries @param {Date} [now] */
export function groupByDay(entries, now = new Date()) {
  /** @type {{ label: string, entries: Activity[] }[]} */
  const groups = [];
  for (const entry of [...entries].sort((a, b) => b.time - a.time)) {
    const label = dayLabel(entry.time, now);
    const last = groups[groups.length - 1];
    if (last && last.label === label) last.entries.push(entry);
    else groups.push({ label, entries: [entry] });
  }
  return groups;
}

/** @param {number} time seconds @param {Date} [now] */
export function relativeTime(time, now = new Date()) {
  const seconds = Math.max(0, Math.round(now.getTime() / 1000 - time));
  if (seconds < 60) return "Just now";
  if (seconds < 3600) return Math.floor(seconds / 60) + " min ago";
  if (seconds < 6 * 3600) return Math.floor(seconds / 3600) + " h ago";
  return clockFormat.format(new Date(time * 1000));
}

/** @param {number} time seconds */
export const exactTime = (time) => exactFormat.format(new Date(time * 1000));

/** @param {Activity} entry */
export function actionsFor(entry) {
  const area = areaOf(entry);
  /** @type {{ id: string, label: string }[]} */
  const actions = [];
  if (area === "game" && entry.game) actions.push({ id: "open-game", label: "Open game" });
  if (area === "deck") {
    actions.push({ id: "view-steps", label: "View sync steps" });
    if (["bad", "warn"].includes(toneOf(entry))) actions.push({ id: "retry-deck", label: "Retry sync" });
  }
  if (area === "vibepollo" && toneOf(entry) === "bad") actions.push({ id: "retry-vibepollo", label: "Retry" });
  return actions;
}

/** @param {Activity} entry */
export const titleOf = (entry) => (entry.name ? entry.name + " · " + plain(entry.message) : plain(entry.message));

/** @param {Activity} entry @param {Map<string, string>} covers */
export function tileFor(entry, covers) {
  const area = areaOf(entry);
  const cover = area === "game" && entry.game ? covers.get(entry.game) : null;
  return cover ? { kind: "cover", src: cover } : { kind: "icon", area };
}

export const TOAST_LIMIT = 2;
export const TOAST_FRESH_SECONDS = 15;

/** @param {string} tone */
export const toastLifetime = (tone) => (tone === "bad" ? null : 5000);

/** @param {Activity[]} entries @param {number | null} seen @param {number} nowSeconds @param {Set<string>} [shown] */
export function freshEntries(entries, seen, nowSeconds, shown = new Set()) {
  if (seen === null) return [];
  return entries.filter((entry) => entry.time >= seen && !shown.has(entryKey(entry)) && entry.kind !== "info" && nowSeconds - entry.time <= TOAST_FRESH_SECONDS);
}

// Live presence: one short message per real change, never for the first answer after start.
/** @type {Record<string, { on: [string, string], off: [string, string] }>} */
export const PRESENCE = {
  deckOnline: { on: ["Steam Deck connected", "good"], off: ["Steam Deck went offline", "neutral"] },
  vibepolloUp: { on: ["Vibepollo is running again", "good"], off: ["Vibepollo stopped answering", "warn"] },
  networkOnline: { on: ["Back online", "good"], off: ["No internet connection. Covers wait until it is back", "warn"] },
};

/** @param {Record<string, any> | null | undefined} before @param {Record<string, any> | null | undefined} after */
export function presenceChanges(before, after) {
  /** @type {{ field: string, text: string, tone: string, key: string }[]} */
  const out = [];
  for (const [field, words] of Object.entries(PRESENCE)) {
    const was = before?.[field];
    const now = after?.[field];
    if (was == null || now == null || was === now) continue;
    const [text, tone] = now ? words.on : words.off;
    out.push({ field, text, tone, key: `presence|${field}|${now ? "on" : "off"}` });
  }
  return out;
}

// The same message within this window is counted on its toast, never shown twice.
export const REPEAT_WINDOW_MS = 10000;

/** @param {number} [windowMs] */
export function createGate(windowMs = REPEAT_WINDOW_MS) {
  /** @type {Map<string, number>} */
  const last = new Map();
  return (/** @type {string} */ key, now = Date.now()) => {
    const before = last.get(key);
    last.set(key, now);
    return before != null && now - before < windowMs ? "repeat" : "new";
  };
}

/** @param {Activity} entry */
export const entryKey = (entry) => [entry.time, entry.kind, entry.game, entry.message].join("|");
