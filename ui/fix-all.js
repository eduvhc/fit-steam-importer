// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { fixPlan, setStatus, toggleSkip, nextStep, fixSummary } from "./fix-all-model.js";
import { ICONS, STATES } from "./deck-run-model.js";
import { invoke, byId, gameKey } from "./common.js";
import { store, waitIdle } from "./live.js";
import { settings } from "./settings.js";
import { toast } from "./activity.js";

export const blankCovers = new Set();
const dialog = byId("fix-all-dialog");
let steps = [];
let running = false;
let stopping = false;

const ACTIONS = {
  cover: (step) => invoke("vibepollo_fix_cover", { key: step.key }),
  stream: (step) => invoke("library_bulk_job", { add: true, target: "vibepollo", keys: [step.key], restart: false }),
  deck: () => invoke("deck_sync", { remove: false }),
  artwork: async (step) => {
    const game = store.get().games.find((item) => gameKey(item) === step.key);
    if (!game) return;
    const closed = new Promise((resolve) => byId("artwork-dialog").addEventListener("close", resolve, { once: true }));
    await (await import("./artwork.js")).openArtwork(game);
    await closed;
  },
};

export function planFixes() {
  return fixPlan(store.get().games, { deckEnabled: !!settings().deckEnabled, excluded: settings().deckExcludedGames || [], blank: [...blankCovers] });
}

function row(step) {
  const item = document.createElement("li");
  item.className = "run-step";
  item.dataset.status = step.status;
  const icon = document.createElement("span");
  icon.className = "run-icon";
  icon.textContent = ICONS[step.status];
  icon.setAttribute("aria-label", STATES[step.status]);
  const body = document.createElement("div");
  body.className = "run-body";
  const head = document.createElement("div");
  head.className = "run-head";
  const title = document.createElement("strong");
  title.textContent = step.title;
  const meta = document.createElement("span");
  meta.className = "run-meta";
  meta.textContent = STATES[step.status];
  head.append(title, meta);
  const summary = document.createElement("span");
  summary.className = "run-summary";
  summary.textContent = step.note || step.detail || "";
  body.append(head, summary);
  item.append(icon, body);
  if (["pending", "skipped"].includes(step.status)) {
    const skip = document.createElement("button");
    skip.type = "button";
    skip.className = "secondary-button small";
    skip.textContent = step.status === "skipped" ? "Include" : "Skip";
    skip.setAttribute("aria-label", skip.textContent + " · " + step.title);
    skip.onclick = () => {
      steps = toggleSkip(steps, step.id);
      paint();
    };
    item.append(skip);
  }
  return item;
}

function paint() {
  byId("fix-all-steps").replaceChildren(...steps.map(row));
  byId("fix-all-outcome").textContent = running ? (stopping ? "Stopping after this step…" : "Working through " + steps.length + (steps.length === 1 ? " fix" : " fixes") + "…") : fixSummary(steps);
  byId("fix-all-stop").hidden = !running;
  byId("fix-all-stop").disabled = stopping;
}

async function run() {
  running = true;
  stopping = false;
  paint();
  for (let step = nextStep(steps); step && !stopping; step = nextStep(steps)) {
    steps = setStatus(steps, step.id, "running");
    paint();
    try {
      if (store.get().busy) await waitIdle({ grace: 0 });
      await ACTIONS[step.kind](step);
      const state = await waitIdle();
      const failed = state.outcome === 1;
      steps = setStatus(steps, step.id, failed ? "failed" : "done", failed ? "See recent activity (the clock button) for what went wrong" : "");
    } catch (error) {
      steps = setStatus(steps, step.id, "failed", String(error));
    }
    paint();
  }
  if (stopping) steps = steps.map((step) => (step.status === "pending" ? { ...step, status: "skipped" } : step));
  running = false;
  paint();
  toast("Fix all · " + fixSummary(steps), steps.some((step) => step.status === "failed") ? "warn" : "good");
}

export function openFixAll() {
  if (running) {
    if (!dialog.open) dialog.showModal();
    return;
  }
  steps = planFixes();
  if (!steps.length) {
    toast("Nothing needs fixing right now.");
    return;
  }
  paint();
  dialog.showModal();
  run();
}

byId("fix-all-stop").onclick = () => {
  stopping = true;
  paint();
};
byId("fix-all-close").onclick = () => dialog.close();
