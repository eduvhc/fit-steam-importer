import { gameKey } from "./common.js";

/** @typedef {import("./bindings").Snapshot} Snapshot */
/** @typedef {import("./bindings").Delta} Delta */
/** @typedef {import("./bindings").Game} Game */
/** @typedef {{ games: Set<string>, status: boolean, log: boolean, all: boolean }} Changed */
/**
 * The window's copy of the view: the Snapshot fields plus what changed in the last update.
 * @typedef {Omit<Snapshot, "games" | "log" | "seq"> & { seq: number, games: Game[], log: import("./bindings").Activity[], changed: Changed }} State
 */

// Status fields arrive with the same camelCase names the state uses (Snapshot and Status in Rust).
/** @type {readonly (keyof import("./bindings").LiveStatus)[]} */
const STATUS = ["busy", "waiting", "outcome", "progress", "prompt", "deckOnline", "steamRunning", "vibepolloUp", "networkOnline", "vibepolloApps", "undo", "deckNote"];

/** @returns {State} */
export function emptyState() {
  return {
    seq: 0,
    games: [],
    busy: false,
    waiting: false,
    outcome: null,
    progress: null,
    prompt: null,
    deckOnline: null,
    steamRunning: null,
    vibepolloUp: null,
    networkOnline: null,
    vibepolloApps: null,
    undo: null,
    deckNote: null,
    log: [],
    changed: { games: new Set(), status: false, log: false, all: true },
  };
}

/** @param {Snapshot} snapshot @returns {State} */
export function fromSnapshot(snapshot) {
  const state = emptyState();
  state.seq = snapshot.seq || 0;
  state.games = snapshot.games || [];
  state.log = snapshot.log || [];
  for (const name of STATUS) /** @type {Record<string, unknown>} */ (state)[name] = snapshot[name] ?? state[name];
  return state;
}

/** @param {State} state @param {Delta | null | undefined} delta @returns {State} */
export function reduce(state, delta) {
  if (!delta || (delta.seq && delta.seq <= state.seq)) return state;
  /** @type {Changed} */
  const changed = { games: new Set(), status: false, log: false, all: false };
  const next = { ...state, seq: delta.seq || state.seq, changed };
  if (delta.upsert?.length || delta.remove?.length || delta.order) {
    const byKey = new Map(state.games.map((game) => [gameKey(game), game]));
    for (const key of delta.remove || []) {
      if (byKey.delete(key)) changed.games.add(key);
    }
    /** @type {string[]} */
    const fresh = [];
    for (const game of delta.upsert || []) {
      const key = gameKey(game);
      if (!byKey.has(key)) fresh.push(key);
      byKey.set(key, game);
      changed.games.add(key);
    }
    const order = delta.order || [...state.games.map(gameKey).filter((key) => byKey.has(key)), ...fresh];
    next.games = order.filter((key) => byKey.has(key)).map((key) => /** @type {Game} */ (byKey.get(key)));
  }
  if (delta.status) {
    for (const name of STATUS) {
      if (name in delta.status) /** @type {Record<string, unknown>} */ (next)[name] = delta.status[name];
    }
    changed.status = true;
  }
  if (delta.reset) {
    next.log = delta.reset;
    changed.log = true;
  } else if (delta.append?.length) {
    next.log = [...state.log, ...delta.append];
    changed.log = true;
  }
  return next;
}

/** @param {State} state @param {string} key @param {Partial<Game>} fields @returns {State} */
export function patchGame(state, key, fields) {
  const index = state.games.findIndex((game) => gameKey(game) === key);
  if (index < 0) return state;
  const games = state.games.slice();
  games[index] = { ...games[index], ...fields };
  return { ...state, games, changed: { games: new Set([key]), status: false, log: false, all: false } };
}

/** @param {State} [initial] */
export function createStore(initial = emptyState()) {
  let state = initial;
  /** @type {Set<(state: State) => void>} */
  const listeners = new Set();
  const emit = () => {
    for (const listener of listeners) listener(state);
  };
  return {
    get: () => state,
    /** @param {(state: State) => void} listener */
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    /** @param {Snapshot} snapshot */
    load(snapshot) {
      state = fromSnapshot(snapshot);
      emit();
    },
    /** @param {Delta} delta */
    apply(delta) {
      const next = reduce(state, delta);
      if (next === state) return false;
      state = next;
      emit();
      return true;
    },
    /**
     * @template T
     * @param {string} key @param {Partial<Game>} fields @param {() => Promise<T>} action
     * @returns {Promise<T>}
     */
    async optimistic(key, fields, action) {
      const before = state.games.find((game) => gameKey(game) === key);
      if (!before) return action();
      state = patchGame(state, key, fields);
      const patched = state.games.find((game) => gameKey(game) === key);
      emit();
      try {
        return await action();
      } catch (error) {
        const now = state.games.find((game) => gameKey(game) === key);
        if (now === patched) {
          state = patchGame(state, key, before);
          emit();
        }
        throw error;
      }
    },
  };
}

/** @param {State} state @param {{ deckEnabled?: boolean, deckAutoSync?: boolean }} [settings] */
export function deckChip(state, { deckEnabled = false, deckAutoSync = true } = {}) {
  if (!deckEnabled) return null;
  if (state.busy && /deck/i.test(state.progress?.label || "")) return { tone: "busy", text: "Updating the Deck…", title: "The Steam Deck is being updated" };
  if (state.deckNote) return { tone: "wait", text: "Deck · update waits", title: state.deckNote };
  if (state.deckOnline === true) return { tone: "on", text: "Deck online", title: deckAutoSync ? "Changes go to the Deck automatically" : "Automatic Deck updates are off" };
  if (state.deckOnline === false) return { tone: "off", text: "Deck offline", title: "Fit checks again every few seconds and updates the Deck when it is back" };
  return null;
}
