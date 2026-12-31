import { invoke, byId } from "./common.js";
import { createStore, deckChip } from "./store.js";
import { presenceChanges } from "./activity-model.js";
import { settings } from "./settings.js";

export const store = createStore();
export const DELTA_CHANNEL = "fit://delta";

let starting = false;
let error = "";
let scheduled = false;
/** @typedef {import("./store.js").State} State */
/** @type {(state: State) => void} */
let painter = () => {};

/** @param {unknown} value */
const message = (value) => (typeof value === "string" ? value : /** @type {{ message?: string } | null | undefined} */ (value)?.message) || "The importer could not complete that action.";

/** @param {string} id @param {boolean} disabled */
function setDisabled(id, disabled) {
  const node = byId(id);
  if (node) node.disabled = disabled;
}

/** @param {boolean} busy */
function controls(busy) {
  for (const id of ["root", "browse", "scan", "restart"]) setDisabled(id, busy);
}

/** @param {State} state */
export function statusText(state) {
  if (state.waiting) return "Waiting for Steam…";
  if (state.busy) return "Working…";
  if (state.outcome === 1) return "Check recent activity for details";
  if (!state.games.length) return "No games found";
  return "In sync";
}

/** @param {string} text */
function alert(text) {
  if (error === text) return;
  error = text;
  invoke("activity_record", { message: text }).catch(() => {});
  byId("status").textContent = text;
}

/** @param {import("./bindings").Prompt | null | undefined} prompt */
function paintPrompt(prompt) {
  const panel = byId("prompt");
  if (!prompt) {
    panel.hidden = true;
    return;
  }
  panel.hidden = false;
  byId("prompt-game").textContent = prompt.game;
  const menu = prompt.kind === "menu";
  byId("prompt-copy").textContent = menu ? "Confirm once you see the game's main menu." : "Quit the game from its own menu, then confirm here.";
  byId("accept").textContent = menu ? "Main menu reached" : "Game is closed";
  byId("reject").textContent = menu ? "Menu didn’t open" : "Stop test";
  setDisabled("accept", false);
  setDisabled("reject", false);
}

/** @param {State} state */
function paintChip(state) {
  const chip = byId("deck-chip");
  if (!chip) return;
  const view = deckChip(state, settings());
  chip.hidden = !view;
  if (!view) return;
  chip.setAttribute("aria-label", view.text.replace(/\bDeck\b/, "Steam Deck"));
  chip.title = view.text + " · " + view.title;
  chip.dataset.tone = view.tone;
}

function paint() {
  scheduled = false;
  const state = store.get();
  controls(state.busy || starting);
  document.body.classList.toggle("working", !!(state.busy || starting));
  byId("status").textContent = error || statusText(state);
  painter(state);
  if (state.changed.all || state.changed.status) paintPrompt(state.prompt);
  paintChip(state);
}

export function schedule() {
  if (scheduled) return;
  scheduled = true;
  requestAnimationFrame(paint);
}

/** @param {string} action */
export async function startJob(action) {
  const state = store.get();
  if (state.busy || starting) return;
  starting = true;
  error = "";
  controls(true);
  try {
    await invoke("library_job", { root: byId("root").value, action, restart: !!byId("restart").checked });
  } catch (failure) {
    alert(message(failure));
  } finally {
    starting = false;
    schedule();
  }
}

/** @param {boolean} value */
async function answer(value) {
  setDisabled("accept", true);
  setDisabled("reject", true);
  try {
    await invoke("library_answer_prompt", { answer: value });
  } catch (failure) {
    alert(message(failure));
  }
}

async function browse() {
  try {
    const path = await invoke("plugin:dialog|open", {
      options: { directory: true, multiple: false, defaultPath: byId("root").value, title: "Choose the games folder" },
    });
    if (typeof path !== "string") return;
    byId("root").value = path;
    byId("root").dispatchEvent(new Event("change"));
    startJob("scan");
  } catch (failure) {
    alert(message(failure));
  }
}

export function softRefresh() {
  return startJob("scan");
}

document.addEventListener(
  "keydown",
  (event) => {
    const key = event.key.toLowerCase();
    if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && key === "r")) {
      event.preventDefault();
      event.stopPropagation();
      if (!event.repeat) softRefresh();
    }
  },
  true,
);

/** @param {(state: State) => void} render */
export async function startLive(render) {
  painter = render;
  store.subscribe(schedule);
  byId("scan").addEventListener("click", () => startJob("scan"));
  byId("accept").addEventListener("click", () => answer(true));
  byId("reject").addEventListener("click", () => answer(false));
  byId("browse").addEventListener("click", browse);
  byId("deck-chip")?.addEventListener("click", () => import("./settings.js").then((module) => module.openLink("deck-chip")));
  /** @type {import("./bindings").Delta[]} */
  const pending = [];
  let loaded = false;
  await window.__TAURI__.event.listen(DELTA_CHANNEL, (event) => (loaded ? store.apply(event.payload) : pending.push(event.payload)));
  store.load(await invoke("library_snapshot"));
  loaded = true;
  let presence = store.get();
  store.subscribe((state) => {
    for (const change of presenceChanges(presence, state)) {
      for (const old of document.querySelectorAll(`#toasts .toast[data-key^="presence|${change.field}|"]`)) old.remove();
      import("./activity.js").then(({ toast }) => toast(change.text, change.tone, change.key));
    }
    presence = state;
  });
  for (const delta of pending) store.apply(delta);
  if (byId("scan-on-start").checked) startJob("scan");
}

/** Resolves once a job has started and finished (or nothing started within `grace`). @param {{ grace?: number, limit?: number }} [options] @returns {Promise<State>} */
export function waitIdle({ grace = 1500, limit = 900000 } = {}) {
  return new Promise((resolve) => {
    const started = Date.now();
    let seenBusy = false;
    /** @type {ReturnType<typeof setInterval> | undefined} */
    let timer;
    let off = () => {};
    const check = (/** @type {State} */ state) => {
      if (state.busy) seenBusy = true;
      const waited = Date.now() - started;
      if ((!state.busy && (seenBusy || waited > grace)) || waited > limit) {
        off();
        clearInterval(timer);
        resolve(state);
      }
    };
    off = store.subscribe(check);
    timer = setInterval(() => check(store.get()), 200);
  });
}
