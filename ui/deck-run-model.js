// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
export const ICONS = { pending: "○", running: "◌", done: "✓", failed: "✕", skipped: "–", cancelled: "■" };
export const STATES = { pending: "Waiting", running: "Running", done: "Done", failed: "Failed", skipped: "Skipped", cancelled: "Cancelled" };
const KINDS = { uninstall: "Uninstall", test: "Test connection", sync: "Sync now", remove: "Remove all from Deck", "plan-sync": "Plan sync", "sync --dry-run": "Dry run" };
const COMMITTED = ["shortcuts", "collections", "restart", "verify"];

export function applyEvent(run, event) {
  if (event.type === "start" || event.type === "finish") return event.run;
  if (!run || event.runId !== run.id) return run;
  return { ...run, steps: run.steps.map((step) => (step.id === event.step.id ? event.step : step)) };
}

export function duration(ms) {
  if (ms == null) return "";
  return ms < 1000 ? ms + " ms" : (ms / 1000).toFixed(1) + " s";
}

export function bytes(count) {
  if (count < 1024) return count + " B";
  if (count < 1048576) return Math.round(count / 1024) + " KB";
  return (count / 1048576).toFixed(1) + " MB";
}

export function stepView(step) {
  const progress = step.total ? step.done / step.total : null;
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
    counter: step.total ? step.done + "/" + step.total + (step.bytes ? " · " + bytes(step.bytes) : "") : "",
    open: step.status === "failed",
  };
}

export const runTitle = (run) => (KINDS[run.kind] || run.kind) + " · " + run.target;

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

export const canCancel = (run) =>
  !!run && run.outcome === "running" && !run.steps.some((step) => COMMITTED.includes(step.id) && step.status !== "pending");

