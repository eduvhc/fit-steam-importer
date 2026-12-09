// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { gameKey } from "./common.js";

export function fixPlan(games, { deckEnabled = false, excluded = [], blank = [] } = {}) {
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

export function setStatus(steps, id, status, note = "") {
  return steps.map((step) => (step.id === id ? { ...step, status, note } : step));
}

export function toggleSkip(steps, id) {
  return steps.map((step) => (step.id === id && ["pending", "skipped"].includes(step.status) ? { ...step, status: step.status === "skipped" ? "pending" : "skipped" } : step));
}

export function nextStep(steps) {
  return steps.find((step) => step.status === "pending") || null;
}

export function fixSummary(steps) {
  const count = (status) => steps.filter((step) => step.status === status).length;
  const parts = [];
  if (count("done")) parts.push(count("done") + " fixed");
  if (count("failed")) parts.push(count("failed") + " failed");
  if (count("skipped")) parts.push(count("skipped") + " skipped");
  return parts.join(" · ") || "Nothing to fix";
}
