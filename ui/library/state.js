// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
// Shared state of the library view and the node caches its parts render into.
import { settings } from "../settings.js";
import { gameKey } from "../common.js";
import { collectionsView } from "../collections.js";

export const key = gameKey;

/** The library view's state. Parts read and write it; library.js owns the render loop. */
export const state = { library: [], events: [], busy: false, focus: "", anchor: "", scope: "", shown: [], naming: null, renaming: "" };
export const selection = new Set();

/** Actions the parts call back into, registered by library.js (avoids import cycles). */
export const view = { renderShelf: () => {}, setScope: (_id) => {}, showGameView: () => {}, showGrid: () => {} };

const nodes = new Map();
const shells = new Map();
let used = new Set();

export function beginPass() { used = new Set(); }

/** A node for `game` in `scope`, rebuilt only when the game or a setting it shows changed. */
export function cached(scope, game, make) {
  const id = scope + "|" + key(game);
  const current = settings();
  const signature = JSON.stringify(game) + "|" + current.coverSize + "|" + current.deckEnabled + "|" + current.showBadges;
  used.add(id);
  const hit = nodes.get(id);
  if (hit && hit.signature === signature) return hit.node;
  const node = make(game);
  nodes.set(id, { signature, node });
  return node;
}

/** A long-lived node made once by `make`. */
export function shell(id, make) {
  used.add("shell|" + id);
  if (!shells.has(id)) shells.set(id, make());
  return shells.get(id);
}

export function reconcile(parent, children) {
  const wanted = new Set(children);
  for (const node of [...parent.childNodes]) if (!wanted.has(node)) node.remove();
  children.forEach((child, index) => {
    if (parent.childNodes[index] !== child) parent.insertBefore(child, parent.childNodes[index] || null);
  });
}

/** Drops cached nodes the last pass did not use. */
export function prune() {
  for (const id of nodes.keys()) if (!used.has(id)) nodes.delete(id);
  for (const id of shells.keys()) if (!used.has("shell|" + id)) shells.delete(id);
}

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
    return { id: collection.id, title: collection.name, user: collection, test: (game) => members.has(key(game)) };
  });
  return [...kinds, ...mine];
}

export const currentScope = () => scopes().find((item) => item.id === state.scope) || null;
export const userScope = () => currentScope()?.user?.id;
export const selectedGames = () => state.library.filter((game) => selection.has(key(game)));
