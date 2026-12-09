import { gameKey } from "./common.js";

const STATUS_FIELDS = {
  busy: "busy",
  waiting: "waiting",
  outcome: "outcome",
  progress: "progress",
  prompt: "prompt",
  deck_online: "deckOnline",
  steam_running: "steamRunning",
  vibepollo_up: "vibepolloUp",
  network_online: "networkOnline",
  vibepollo_apps: "vibepolloApps",
  undo: "undo",
  deck_note: "deckNote",
};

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

export function fromSnapshot(snapshot) {
  const state = emptyState();
  state.seq = snapshot.seq || 0;
  state.games = snapshot.games || [];
  state.log = snapshot.log || [];
  for (const [field, name] of Object.entries(STATUS_FIELDS)) state[name] = snapshot[field] ?? state[name];
  return state;
}

export function reduce(state, delta) {
  if (!delta || (delta.seq && delta.seq <= state.seq)) return state;
  const changed = { games: new Set(), status: false, log: false, all: false };
  const next = { ...state, seq: delta.seq || state.seq, changed };
  if (delta.upsert?.length || delta.remove?.length || delta.order) {
    const byKey = new Map(state.games.map((game) => [gameKey(game), game]));
    for (const key of delta.remove || []) {
      if (byKey.delete(key)) changed.games.add(key);
    }
    const fresh = [];
    for (const game of delta.upsert || []) {
      const key = gameKey(game);
      if (!byKey.has(key)) fresh.push(key);
      byKey.set(key, game);
      changed.games.add(key);
    }
    const order = delta.order || [...state.games.map(gameKey).filter((key) => byKey.has(key)), ...fresh];
    next.games = order.filter((key) => byKey.has(key)).map((key) => byKey.get(key));
  }
  if (delta.status) {
    for (const [field, name] of Object.entries(STATUS_FIELDS)) {
      if (field in delta.status) next[name] = delta.status[field];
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

export function patchGame(state, key, fields) {
  const index = state.games.findIndex((game) => gameKey(game) === key);
  if (index < 0) return state;
  const games = state.games.slice();
  games[index] = { ...games[index], ...fields };
  return { ...state, games, changed: { games: new Set([key]), status: false, log: false, all: false } };
}

export function createStore(initial = emptyState()) {
  let state = initial;
  const listeners = new Set();
  const emit = () => {
    for (const listener of listeners) listener(state);
  };
  return {
    get: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    load(snapshot) {
      state = fromSnapshot(snapshot);
      emit();
    },
    apply(delta) {
      const next = reduce(state, delta);
      if (next === state) return false;
      state = next;
      emit();
      return true;
    },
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

export function deckChip(state, { deckEnabled = false, deckAutoSync = true } = {}) {
  if (!deckEnabled) return null;
  if (state.busy && /deck/i.test(state.progress?.label || "")) return { tone: "busy", text: "Updating the Deck…", title: "The Steam Deck is being updated" };
  if (state.deckNote) return { tone: "wait", text: "Deck · update waits", title: state.deckNote };
  if (state.deckOnline === true) return { tone: "on", text: "Deck online", title: deckAutoSync ? "Changes go to the Deck automatically" : "Automatic Deck updates are off" };
  if (state.deckOnline === false) return { tone: "off", text: "Deck offline", title: "Fit checks again every few seconds and updates the Deck when it is back" };
  return null;
}
