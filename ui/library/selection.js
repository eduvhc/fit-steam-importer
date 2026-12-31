// Selecting games: click, Ctrl and Shift ranges, select all, and painting the result.
import { renderHeader } from "../game-header.js";
import { renderActivity } from "../activity.js";
import { state, selection, key, selectedGames } from "./state.js";

export function selectAll() {
  selection.clear();
  for (const game of state.shown) selection.add(key(game));
  state.anchor = state.shown[0] ? key(state.shown[0]) : "";
  paintSelection();
}

/** @param {import("../bindings").Game} game @param {{ shiftKey?: boolean, ctrlKey?: boolean, metaKey?: boolean }} event */
export function choose(game, event) {
  const picked = key(game);
  if (event.shiftKey && state.anchor) {
    const order = state.shown.map(key);
    const [from, to] = [order.indexOf(state.anchor), order.indexOf(picked)].sort((a, b) => a - b);
    if (from >= 0 && to >= 0) {
      if (!(event.ctrlKey || event.metaKey)) selection.clear();
      order.slice(from, to + 1).forEach((item) => selection.add(item));
    }
  } else if (event.ctrlKey || event.metaKey) {
    if (selection.has(picked) && selection.size > 1) selection.delete(picked);
    else selection.add(picked);
    state.anchor = picked;
  } else {
    selection.clear();
    selection.add(picked);
    state.anchor = picked;
  }
  state.focus = picked;
  paintSelection();
}

export function paintSelection() {
  for (const control of /** @type {NodeListOf<HTMLElement>} */ (document.querySelectorAll(".tile[data-key], .row[data-key], [role=option][data-key]"))) {
    const selected = String(selection.has(control.dataset.key ?? ""));
    if (control.getAttribute("aria-selected") !== selected) control.setAttribute("aria-selected", selected);
  }
  const current = state.library.find((game) => key(game) === state.focus);
  renderHeader(current, selectedGames(), state.busy);
  renderActivity(state.events, current, state.library);
}

document.addEventListener("keydown", (event) => {
  if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "a") return;
  if (/** @type {Element} */ (event.target).closest?.("input, textarea, dialog")) return;
  event.preventDefault();
  selectAll();
});
