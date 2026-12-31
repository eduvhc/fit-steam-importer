// Shared state of the library view and the node caches its parts render into.
import { settings } from "../settings.js";
import { gameKey } from "../common.js";
import { collectionsView } from "../collections.js";

export const key = gameKey;

/**
 * The library view's state. Parts read and write it; library.js owns the render loop.
 * @type {{ library: import("../bindings").Game[], events: import("../bindings").Activity[], busy: boolean, focus: string, anchor: string,
 *   scope: string, shown: import("../bindings").Game[], naming: { keys: string[] } | null, renaming: string }}
 */
export const state = { library: [], events: [], busy: false, focus: "", anchor: "", scope: "", shown: [], naming: null, renaming: "" };
/** @type {Set<string>} */
export const selection = new Set();

/** Actions the parts call back into, registered by library.js (avoids import cycles). */
/** @type {{ renderShelf: () => void, setScope: (id: string) => void, showGameView: () => void, showGrid: () => void }} */
export const view = { renderShelf: () => {}, setScope: (_id) => {}, showGameView: () => {}, showGrid: () => {} };

/** @type {Map<string, { signature: string, node: any }>} */
const nodes = new Map();
/** @type {Map<string, any>} */
const shells = new Map();
let used = new Set();

export function beginPass() { used = new Set(); }

/** A tile for `game`, rebuilt only when the game or a setting it shows changed. */
/** @template T @param {import("../bindings").Game} game @param {(game: import("../bindings").Game) => T} make @returns {T} */
export function cached(game, make) {
  const id = key(game);
  const current = settings();
  const signature = JSON.stringify(game) + "|" + current.coverSize + "|" + current.deckEnabled + "|" + current.showBadges;
  const hit = nodes.get(id);
  if (hit && hit.signature === signature) return hit.node;
  const node = make(game);
  nodes.set(id, { signature, node });
  return node;
}

/** A long-lived node made once by `make`. */
/** @template T @param {string} id @param {() => T} make @returns {T} */
export function shell(id, make) {
  used.add("shell|" + id);
  if (!shells.has(id)) shells.set(id, make());
  return shells.get(id);
}

/** Makes `parent`'s children exactly `children`, moving only what changed. @param {Node} parent @param {Node[]} children */
export function reconcile(parent, children) {
  const wanted = new Set(children);
  for (const node of [...parent.childNodes]) if (!wanted.has(node)) node.remove();
  children.forEach((child, index) => {
    if (parent.childNodes[index] !== child) parent.insertBefore(child, parent.childNodes[index] || null);
  });
}

/** Retain filtered tiles until the game leaves the library. @param {Set<string>} libraryKeys */
export function prune(libraryKeys) {
  for (const id of nodes.keys()) if (!libraryKeys.has(id)) nodes.delete(id);
  for (const id of shells.keys()) if (!used.has("shell|" + id)) shells.delete(id);
}

/** @type {{ id: string, title: string, test: (game: import("../bindings").Game) => boolean }[]} */
const KINDS = [
  { id: "local", title: "Non-Steam games", test: (game) => game.app_id == null },
  { id: "steam", title: "Steam games", test: (game) => game.app_id != null },
];

/** The sidebar scopes: the two kinds (in the chosen order), then the user's collections. */
export function scopes() {
  const steamFirst = settings().collectionOrder === "steam-first";
  const kinds = (steamFirst ? [...KINDS].reverse() : KINDS).map((item) => ({ ...item, user: null }));
  const mine = collectionsView().collections.map((collection) => {
    const members = new Set(collection.members);
    return { id: collection.id, title: collection.name, user: collection, members, test: (/** @type {import("../bindings").Game} */ game) => members.has(key(game)) };
  });
  return [...kinds, ...mine];
}

export const currentScope = () => scopes().find((item) => item.id === state.scope) || null;
export const userScope = () => currentScope()?.user?.id;
export const selectedGames = () => state.library.filter((game) => selection.has(key(game)));
