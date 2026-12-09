import { PLACES, ACTIONS } from "./words.js";

/** @typedef {import("./bindings").Game} Game */

/** @param {Game} game @returns {"attention" | "ready" | "partial" | "new"} */
export function statusState(game) {
  if (game.cover_issue || game.status === "Needs review") return "attention";
  const steam = game.app_id != null || game.shortcut_id != null;
  if (steam && game.vibepollo) return "ready";
  if (steam || game.vibepollo) return "partial";
  return "new";
}

export const STATUS_LABELS = {
  ready: "Ready to stream",
  partial: "Partly set up",
  attention: "Needs attention",
  new: "Not added yet",
};

/** @param {Game} game @param {{ deckEnabled?: boolean, excluded?: boolean }} [options] */
export function availability(game, { deckEnabled = false, excluded = false } = {}) {
  const steamGame = game.app_id != null;
  const inSteam = steamGame || game.shortcut_id != null;
  const steam = {
    id: "steam",
    name: PLACES.steam,
    state: inSteam ? "done" : "todo",
    detail: steamGame ? "In the Steam library" : inSteam ? "Added to Steam" : "Not in Steam yet",
  };
  const vibepollo = {
    id: "vibepollo",
    name: PLACES.vibepollo,
    state: game.vibepollo ? "done" : inSteam ? "todo" : "waiting",
    detail: game.vibepollo === "synced" ? "Ready · set up by Vibepollo" : game.vibepollo ? "Ready to stream" : inSteam ? "Not set up yet" : "Add to Steam first",
  };
  let deck;
  if (!deckEnabled) deck = { state: "off", detail: "Deck updates are off in Settings", toggle: null };
  else if (!game.vibepollo && game.deck) deck = { state: "todo", detail: "Leaves with the next update", toggle: null };
  else if (!game.vibepollo) deck = { state: "waiting", detail: "Needs streaming first", toggle: null };
  else if (excluded) deck = { state: "off", detail: "Off · removed on the next update", toggle: { on: false } };
  else if (game.deck) deck = { state: "done", detail: "In the Deck library", toggle: { on: true } };
  else deck = { state: "todo", detail: "Added on the next Deck update", toggle: { on: true } };
  return [steam, vibepollo, { id: "deck", name: PLACES.deck, ...deck }];
}

/** @typedef {{ id: string, label: string, short: string, tone: string }} Badge */
/** @param {Game} game @param {{ deckEnabled?: boolean }} [options] */
export function badgeStack(game, { deckEnabled = false } = {}) {
  /** @type {Badge[]} */
  const list = [];
  if (statusState(game) === "attention") list.push({ id: "attention", label: "Needs attention", short: "Attention", tone: "warn" });
  if (game.app_id == null && game.shortcut_id == null) list.push({ id: "steam", label: "Not in Steam", short: "No Steam", tone: "missing" });
  if (!game.vibepollo) list.push({ id: "stream", label: "Not streaming", short: "No stream", tone: "missing" });
  else if (deckEnabled && !game.deck && !game.deck_excluded) list.push({ id: "deck", label: "Not on the Deck yet", short: "No Deck", tone: "missing" });
  return list;
}

export const READY_EVERYWHERE = "Ready everywhere";

/** @param {number} count @param {{ height: number, size?: number, gap?: number, inset?: number }} box */
export function stackLayout(count, { height, size = 22, gap = 4, inset = 6 }) {
  const room = Math.max(0, height - inset * 2);
  const fits = Math.max(0, Math.floor((room + gap) / (size + gap)));
  if (count <= fits) return { shown: count, more: 0 };
  const shown = Math.max(0, fits - 1);
  return { shown, more: count - shown };
}

/** @type {Record<string, (a: Game, b: Game) => number>} */
const SORTS = {
  name: (a, b) => a.name.localeCompare(b.name),
  "name-desc": (a, b) => b.name.localeCompare(a.name),
  status: (a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name),
};
const RANKS = { attention: 0, new: 1, partial: 2, ready: 3 };
/** @param {Game} game */
const rank = (game) => RANKS[statusState(game)];

/**
 * The games the grid shows, the attention count and the empty-state text.
 * @param {Game[]} games
 * @param {{ query?: string, sort?: string, inCollection?: (game: Game) => boolean, order?: ((games: Game[]) => Game[]) | null }} [options]
 */
export function gridView(games, { query = "", sort = "name", inCollection = () => true, order = null } = {}) {
  const needle = query.trim().toLocaleLowerCase();
  const scoped = games.filter(inCollection);
  const matching = scoped.filter((game) => game.name.toLocaleLowerCase().includes(needle));
  const visible = order ? order(matching) : matching.sort(SORTS[sort] || SORTS.name);
  const searching = !!needle;
  return {
    games: visible,
    attention: scoped.filter((game) => statusState(game) === "attention").length,
    empty: visible.length ? null : emptyText(scoped.length, searching),
  };
}

/** @param {number} count */
export const attentionText = (count) => (count ? count + (count === 1 ? " game needs attention" : " games need attention") : "");

/** @param {number} total @param {boolean} searching */
function emptyText(total, searching) {
  if (searching) return { title: "No games match", hint: "Try another search, or press Esc to clear it." };
  if (!total) return { title: "No games here yet", hint: "Choose a games folder in Settings, or drag games onto a collection." };
  return { title: "Nothing to show", hint: "" };
}

/** @type {Record<string, string>} */
const ADD_LABELS = { steam: ACTIONS["add-steam"], vibepollo: ACTIONS["add-vibepollo"], both: ACTIONS["add-both"] };

/** @param {Game | null | undefined} game @param {{ addTarget?: string | null }} [options] */
export function primaryAction(game, { addTarget = null } = {}) {
  if (!game) return null;
  if (game.cover_issue) return { id: "fix-cover", label: "Fix cover", tone: "warn" };
  if (game.app_id == null && game.status === "Needs review") return { id: "executable", label: "Choose executable", tone: "warn" };
  if (addTarget) return { id: "add", target: addTarget, label: ADD_LABELS[addTarget] };
  if (game.app_id == null && game.target && game.status === "Ready to test") return { id: "test", label: "Test launch" };
  if (game.app_id == null && game.shortcut_id != null) return { id: "test", label: "Test launch" };
  if (game.app_id != null || game.shortcut_id != null) return { id: "artwork", label: "Manage artwork", tone: "quiet" };
  return null;
}

export const STEP_STATUS = {
  done: { icon: "good", text: "Done" },
  todo: { icon: "attention", text: "Not yet" },
  waiting: { icon: "info", text: "Waiting" },
  off: { icon: "info", text: "Off" },
};

/** @param {{ id: string, state: string }} step @param {Game} game @param {{ deckEnabled?: boolean }} [options] */
export function stepActions(step, game, { deckEnabled = false } = {}) {
  const local = game.app_id == null;
  if (step.id === "steam") {
    if (step.state === "todo" && local) return [{ id: "add-steam", label: "Add to Steam" }];
    if (step.state === "done" && local && game.shortcut_id != null) return [{ id: "remove-steam", label: "Remove from Steam", danger: true }];
    return [];
  }
  if (step.id === "vibepollo") {
    if (step.state === "todo") return [{ id: "add-vibepollo", label: ACTIONS["add-vibepollo"] }];
    if (step.state === "done" && game.vibepollo !== "synced") return [{ id: "remove-vibepollo", label: ACTIONS["remove-vibepollo"], danger: true }];
    return [];
  }
  if (!deckEnabled) return [{ id: "deck-settings", label: "Set up the Deck" }];
  if (step.state === "todo" || step.state === "done") return [{ id: "deck-sync", label: ACTIONS["deck-sync"] }];
  return [];
}

/** @param {{ label: string }[]} list */
export function badgeLegend(list) {
  return list.length ? list.map((item) => item.label).join(" · ") : READY_EVERYWHERE;
}

/** Which tile an arrow key moves to. @param {{ top: number, left: number }[]} boxes @param {number} from @param {string} key */
export function gridStep(boxes, from, key) {
  const here = boxes[from];
  if (!here) return from;
  if (key === "ArrowRight") return Math.min(boxes.length - 1, from + 1);
  if (key === "ArrowLeft") return Math.max(0, from - 1);
  const down = key === "ArrowDown";
  const rows = boxes.map((box) => box.top).filter((top) => (down ? top > here.top + 1 : top < here.top - 1));
  if (!rows.length) return from;
  const row = down ? Math.min(...rows) : Math.max(...rows);
  let best = from;
  let distance = Infinity;
  boxes.forEach((box, index) => {
    if (Math.abs(box.top - row) > 1) return;
    const gap = Math.abs(box.left - here.left);
    if (gap < distance) [best, distance] = [index, gap];
  });
  return best;
}
