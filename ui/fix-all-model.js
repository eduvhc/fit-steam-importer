import { gameKey } from "./common.js";

/** @typedef {{ id: string, kind: "cover" | "artwork" | "stream" | "deck", key?: string, title: string, detail: string, status: string, note?: string }} FixStep */

/**
 * The Fix all plan for `games`.
 * @param {import("./bindings").Game[]} games
 * @param {{ deckEnabled?: boolean, excluded?: string[], blank?: string[] }} [options]
 * @returns {FixStep[]}
 */
export function fixPlan(games, { deckEnabled = false, excluded = [], blank = [] } = {}) {
  /** @type {Omit<FixStep, "status">[]} */
  const steps = [];
  for (const game of games) {
    if (game.cover_issue && game.vibepollo)
      steps.push({ id: "cover:" + gameKey(game), kind: "cover", key: gameKey(game), title: "Fix the cover of " + game.name, detail: game.cover_issue });
  }
  for (const game of games) {
    const placeholder = game.app_id == null && game.shortcut_id != null && !game.cover;
    if (placeholder || blank.includes(gameKey(game)))
      steps.push({ id: "artwork:" + gameKey(game), kind: "artwork", key: gameKey(game), title: "Find artwork for " + game.name, detail: "Pick a cover, for example from SteamGridDB" });
  }
  for (const game of games) {
    const onPc = game.app_id != null || game.shortcut_id != null;
    if (onPc && !game.vibepollo && (game.app_id != null || game.target))
      steps.push({ id: "stream:" + gameKey(game), kind: "stream", key: gameKey(game), title: "Stream " + game.name + " to TV & Deck", detail: "Adds it to Vibepollo" });
  }
  const skip = new Set(excluded);
  const deckChanges = games.filter((game) => (game.vibepollo && !game.deck && !skip.has(gameKey(game))) || (!game.vibepollo && game.deck)).length;
  if (deckEnabled && (deckChanges || steps.some((step) => step.kind === "stream")))
    steps.push({ id: "deck", kind: "deck", title: "Update the Steam Deck", detail: deckChanges ? deckChanges + (deckChanges === 1 ? " game changes" : " games change") : "After the games above" });
  return steps.map((step) => ({ ...step, status: "pending" }));
}

/** @param {FixStep[]} steps @param {string} id @param {string} status @param {string} [note] */
export function setStatus(steps, id, status, note = "") {
  return steps.map((step) => (step.id === id ? { ...step, status, note } : step));
}

/** @param {FixStep[]} steps @param {string} id */
export function toggleSkip(steps, id) {
  return steps.map((step) => (step.id === id && ["pending", "skipped"].includes(step.status) ? { ...step, status: step.status === "skipped" ? "pending" : "skipped" } : step));
}

/** @param {FixStep[]} steps */
export function nextStep(steps) {
  return steps.find((step) => step.status === "pending") || null;
}

/** @param {FixStep[]} steps */
export function fixSummary(steps) {
  const count = (/** @type {string} */ status) => steps.filter((step) => step.status === status).length;
  const parts = [];
  if (count("done")) parts.push(count("done") + " fixed");
  if (count("failed")) parts.push(count("failed") + " failed");
  if (count("skipped")) parts.push(count("skipped") + " skipped");
  return parts.join(" · ") || "Nothing to fix";
}
