import { applyEvent, stepView, runTitle, outcomeText, canCancel } from "./deck-run-model.js";
import { iconTile } from "./icons.js";
import { invoke, byId } from "./common.js";

const dialog = byId("deck-run-dialog");
/** @type {import("./bindings").Run | null} */
let current = null;
const opened = new Set();

/** @param {import("./bindings").Step} step */
function stepRow(step) {
  const view = stepView(step);
  const item = document.createElement("li");
  item.className = "run-step";
  item.dataset.status = view.status;
  const icon = document.createElement("span");
  icon.className = "run-icon";
  icon.textContent = view.icon;
  icon.setAttribute("aria-label", view.state);
  const body = document.createElement("div");
  body.className = "run-body";
  const head = document.createElement("div");
  head.className = "run-head";
  const title = document.createElement("strong");
  title.textContent = view.title;
  const meta = document.createElement("span");
  meta.className = "run-meta";
  meta.textContent = view.meta;
  head.append(title, meta);
  body.append(head);
  if (view.summary) {
    const summary = document.createElement("span");
    summary.className = "run-summary";
    summary.textContent = view.summary;
    body.append(summary);
  }
  if (view.hint) {
    const hint = document.createElement("span");
    hint.className = "run-hint";
    hint.textContent = view.hint;
    body.append(hint);
  }
  if (view.progress != null && view.status === "running") {
    const bar = document.createElement("progress");
    bar.max = 1;
    bar.value = view.progress;
    bar.title = view.counter;
    body.append(bar);
  }
  if (view.details.length) {
    const details = document.createElement("details");
    details.open = view.open || opened.has(view.id);
    details.ontoggle = () => (details.open ? opened.add(view.id) : opened.delete(view.id));
    const summary = document.createElement("summary");
    summary.textContent = "Details";
    const text = document.createElement("pre");
    text.textContent = view.details.join("\n");
    details.append(summary, text);
    body.append(details);
  }
  item.append(icon, body);
  return item;
}

function render() {
  if (!current) {
    byId("deck-run-heading").replaceChildren(iconTile("deck"), "Steam Deck");
    byId("deck-run-outcome").textContent = "No Steam Deck run yet.";
    byId("deck-run-steps").replaceChildren();
    byId("deck-run-cancel").hidden = true;
    return;
  }
  byId("deck-run-heading").replaceChildren(iconTile(current.kind === "uninstall" ? "uninstall" : "deck"), runTitle(current));
  const outcome = byId("deck-run-outcome");
  outcome.textContent = outcomeText(current);
  outcome.dataset.outcome = current.outcome;
  byId("deck-run-steps").replaceChildren(...current.steps.map(stepRow));
  const cancel = byId("deck-run-cancel");
  cancel.hidden = current.outcome !== "running";
  cancel.disabled = !canCancel(current);
  cancel.title = cancel.disabled ? "Deck files are being written; the run finishes on its own." : "";
}

function show() {
  render();
  if (!dialog.open) dialog.showModal();
}

export async function openLastRun() {
  try {
    const run = await invoke("deck_last_run");
    if (run && (!current || run.id >= current.id)) current = run;
  } catch {}
  show();
}

byId("deck-run-close").onclick = () => dialog.close();
byId("deck-run-cancel").onclick = async () => {
  byId("deck-run-cancel").disabled = true;
  byId("deck-run-outcome").textContent = "Cancelling after the current step…";
  await invoke("deck_cancel").catch(() => {});
};

/** @param {{ payload: import("./bindings").Event }} message */
function onRun({ payload }) {
  if (payload.type === "start") opened.clear();
  current = applyEvent(current, payload);
  if (payload.type === "start") show();
  else if (dialog.open) render();
}

// Deck and uninstall step events arrive on one channel the backend keeps for this window.
/** @type {{ onmessage: (message: import("./bindings").Event) => void }} */
const runs = new window.__TAURI__.core.Channel();
runs.onmessage = (payload) => onRun({ payload });
invoke("deck_watch_runs", { runs }).catch(() => {});
