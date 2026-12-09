// What the game menu offers for a selection: pure functions, tested in ui-tests (no DOM).
import { gameKey } from "./common.js";

/** @typedef {import("./bindings").Game} Game */
/** @typedef {"steam" | "vibepollo" | "both"} Target */

/** @param {Game} game @param {boolean} add */
const steamApplies = (game, add) =>
  game.app_id == null &&
  (add ? game.shortcut_id == null && game.store_id != null : game.shortcut_id != null);
/** @param {Game} game @param {boolean} add */
const vibepolloApplies = (game, add) =>
  add ? !game.vibepollo && (game.app_id != null || !!game.target) : game.vibepollo === "added";

/** Where an add or remove applies to some of `games`. @param {Game[]} games @param {boolean} add @returns {Target[]} */
export function offered(games, add) {
  const steam = games.some((game) => steamApplies(game, add));
  const vibepollo = games.some((game) => vibepolloApplies(game, add));
  return /** @type {Target[]} */ ([steam && "steam", vibepollo && "vibepollo", steam && vibepollo && "both"].filter(Boolean));
}

/** @param {Game[]} games @param {boolean} add @returns {Target | undefined} */
export function preferred(games, add) {
  const options = offered(games, add);
  return options.includes("both") ? "both" : options[0];
}

/** The games an action on `target` changes. @param {Game[]} games @param {boolean} add @param {Target} target */
export function affected(games, add, target) {
  return games.filter(
    (game) =>
      (target !== "vibepollo" && steamApplies(game, add)) ||
      (target !== "steam" && vibepolloApplies(game, add)),
  );
}

/** @type {Record<string, string>} */
const REMOVE_LABELS = { "remove-steam": "Remove from Steam", "remove-vibepollo": "Stop streaming", "remove-both": "Remove from Steam and streaming", "deck-sync": "Don’t sync to Deck", uninstall: "Uninstall…" };

/**
 * The Remove dialog's choices for `games`.
 * @param {Game[]} games
 * @param {{ deckEnabled?: boolean, excluded?: string[], idle?: boolean }} [options]
 */
export function removeChoices(games, { deckEnabled = false, excluded = [], idle = true } = {}) {
  const choices = idle ? offered(games, false).map((target) => "remove-" + target) : [];
  if (deckEnabled && games.some((game) => game.vibepollo) && !games.every((game) => excluded.includes(gameKey(game)))) choices.push("deck-sync");
  if (idle && games.length === 1 && games[0].app_id == null) choices.push("uninstall");
  return choices.map((id) => ({ id, label: REMOVE_LABELS[id] }));
}

