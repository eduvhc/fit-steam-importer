export const PLACES = { steam: "On my PC", vibepollo: "Streams to TV & Deck", deck: "On the Deck" };

export const ACTIONS = {
  "add-steam": "Add to Steam",
  "add-vibepollo": "Stream to TV & Deck",
  "add-both": "Add to Steam & stream",
  "remove-steam": "Remove from Steam",
  "remove-vibepollo": "Stop streaming",
  "remove-both": "Remove from Steam & streaming",
  "deck-sync": "Update the Deck now",
};

/** @type {[RegExp, string | ((word: string) => string)][]} */
const PHRASES = [
  [/^Vibepollo has no cover$/, "The streaming cover is missing"],
  [/^Added to Vibepollo$/, "Now streams to TV & Deck"],
  [/^Removed from Vibepollo$/, "No longer streams to TV & Deck"],
  [/^Not added to Vibepollo$/, "Could not set up streaming"],
  [/^Vibepollo was not changed$/, "Streaming was not changed"],
  [/^Added to Steam$/, "Added to Steam on this PC"],
  [/^Removed from Steam$/, "Removed from Steam on this PC"],
  [/^Steam capsule restored$/, "Cover restored in Steam"],
  [/^Cover reverted by Vibepollo$/, "Vibepollo put its old cover back"],
  [/^Vibepollo Steam sync requested$/, "Asked Vibepollo to refresh from Steam"],
  [/^Changed the Steam launcher$/, "Changed how Steam starts the game"],
  [/Steam Deck sync/g, "Deck update"],
  [/\bshortcuts?\b/gi, (word) => (word.toLowerCase().endsWith("s") ? "games" : "game")],
  [/\bcapsules?\b/gi, (word) => (word.toLowerCase().endsWith("s") ? "covers" : "cover")],
  [/\bimage-path\b/gi, "cover"],
  [/\bapp ?ids?\b/gi, "Steam ID"],
];

/** Swaps technical words for plain ones. @template {string | null | undefined} T @param {T} text @returns {T} */
export function plain(text) {
  if (!text) return text;
  return /** @type {T} */ (PHRASES.reduce((value, [pattern, replacement]) => value.replace(pattern, /** @type {string} */ (replacement)), String(text)));
}
