/** @typedef {import("./bindings").Run} Run */
/** @typedef {import("./bindings").Step} Step */

/** @type {Record<string, string>} */
export const ICONS = { pending: "○", running: "◌", done: "✓", failed: "✕", skipped: "–", cancelled: "■" };
/** @type {Record<string, string>} */
export const STATES = { pending: "Waiting", running: "Running", done: "Done", failed: "Failed", skipped: "Skipped", cancelled: "Cancelled" };
/** @type {Record<string, string>} */
const KINDS = { uninstall: "Uninstall", test: "Test connection", sync: "Sync now", remove: "Remove all from Deck", "plan-sync": "Plan sync", "sync --dry-run": "Dry run" };
/** @type {string[]} */
const COMMITTED = ["shortcuts", "collections", "restart", "verify"];

/** @param {Run | null} run @param {import("./bindings").Event} event @returns {Run | null} */
export function applyEvent(run, event) {
  if (event.type === "start" || event.type === "finish") return event.run;
  if (!run || event.runId !== run.id) return run;
  const changed = event.step;
  return { ...run, steps: run.steps.map((step) => (step.id === changed.id ? changed : step)) };
}

/** @param {number | null | undefined} ms */
export function duration(ms) {
  if (ms == null) return "";
  return ms < 1000 ? ms + " ms" : (ms / 1000).toFixed(1) + " s";
}

/** @param {number} count */
export function bytes(count) {
  if (count < 1024) return count + " B";
  if (count < 1048576) return Math.round(count / 1024) + " KB";
  return (count / 1048576).toFixed(1) + " MB";
}

/** @param {Step} step */
export function stepView(step) {
  const done = step.done ?? 0;
  const progress = step.total ? done / step.total : null;
  return {
    id: step.id,
    status: step.status,
    icon: ICONS[step.status] || ICONS.pending,
    state: STATES[step.status] || step.status,
    title: step.title,
    meta: duration(step.durationMs),
    summary: step.problem ? step.problem.title : step.summary,
    hint: step.problem ? step.problem.hint : "",
    details: step.problem ? [...step.details, step.problem.raw].filter(Boolean) : step.details,
    progress,
    counter: step.total ? done + "/" + step.total + (step.bytes ? " · " + bytes(step.bytes) : "") : "",
    open: step.status === "failed",
  };
}

/** @param {Run} run */
export const runTitle = (run) => (KINDS[run.kind] || run.kind) + " · " + run.target;

/** @param {Run} run */
export function outcomeText(run) {
  const failed = run.steps.find((step) => step.status === "failed");
  if (run.outcome === "running") {
    const current = run.steps.find((step) => step.status === "running");
    return current ? current.title + "…" : "Starting…";
  }
  if (run.outcome === "cancelled") return "Cancelled between steps. Finished steps stay applied.";
  if (failed) return failed.problem ? failed.problem.title : "Failed";
  return run.kind === "test" ? "Connected" : "Finished";
}

/** @param {Run | null | undefined} run */
export const canCancel = (run) =>
  !!run && run.outcome === "running" && !run.steps.some((step) => COMMITTED.includes(step.id) && step.status !== "pending");

