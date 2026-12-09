import { PLACES, plain } from "./words.js";
import { settings } from "./settings.js";
import { icon } from "./icons.js";

/** @typedef {import("./bindings").Game} Game */

/** @param {string} name */
export const glyph = (name) => icon(name, "glyph");

/** @param {Game} game */
export function destinations(game) {
  const steamGame = game.app_id != null;
  const inSteam = steamGame || game.shortcut_id != null;
  const deck = settings().deckEnabled
    ? [{ id: "deck", name: PLACES.deck, on: !!game.deck, state: game.deck ? "In the Deck library" : "Not on the Deck" }]
    : [];
  return [
    {
      id: "steam",
      name: PLACES.steam,
      on: inSteam,
      state: steamGame ? "In the Steam library" : inSteam ? "Added to Steam" : "Not in Steam yet",
    },
    {
      id: "stream",
      name: PLACES.vibepollo,
      on: !!game.vibepollo,
      state: game.vibepollo === "synced" ? "Ready · set up by Vibepollo" : game.vibepollo ? "Ready to stream" : "Not set up yet",
    },
    ...deck,
  ];
}

/** @param {Game} game @returns {string | null} */
export function attention(game) {
  if (game.cover_issue) return plain(game.cover_issue);
  if (game.app_id == null && game.status === "Needs review") return game.note || "Needs review";
  return null;
}

/** @param {Game} game */
export function coverState(game) {
  const lit = destinations(game).slice(0, 2).filter((item) => item.on).length;
  return lit === 2 ? "full" : lit === 1 ? "partial" : "none";
}

/** @param {Game} game */
export const summary = (game) =>
  destinations(game)
    .map((item) => item.name + ": " + item.state)
    .concat(attention(game) ? ["Needs attention: " + attention(game)] : [])
    .join(" · ");

