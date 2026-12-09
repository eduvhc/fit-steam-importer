import { tauri } from "./setup.js";
import test from "node:test";
import assert from "node:assert/strict";
import { applyEvent, stepView, runTitle, outcomeText, canCancel, duration, bytes, ICONS } from "../ui/deck-run-model.js";

const step = (id, status, extra = {}) => ({ id, title: id, status, summary: "", details: [], durationMs: null, done: null, total: null, bytes: null, problem: null, ...extra });
const ids = ["connect", "read", "plan", "artwork", "shortcuts", "collections", "restart", "verify"];
const run = (statuses, extra = {}) => ({ id: 7, kind: "sync", target: "deck@steamdeck.local", started: 0, outcome: "running", steps: ids.map((id, index) => step(id, statuses[index] || "pending")), ...extra });

test("events build the run step by step and ignore other runs", () => {
  let current = applyEvent(null, { type: "start", run: run([]) });
  current = applyEvent(current, { type: "step", runId: 7, step: step("connect", "done", { durationMs: 420 }) });
  current = applyEvent(current, { type: "step", runId: 99, step: step("read", "failed") });
  assert.deepEqual(current.steps.map((item) => item.status).slice(0, 2), ["done", "pending"]);
  assert.equal(current.steps[0].durationMs, 420);
  const finished = applyEvent(current, { type: "finish", run: { ...current, outcome: "done" } });
  assert.equal(finished.outcome, "done");
});

test("each status has its own icon and durations and sizes read naturally", () => {
  assert.equal(new Set(Object.values(ICONS)).size, 6);
  assert.equal(stepView(step("connect", "done")).icon, "✓");
  assert.equal(stepView(step("connect", "failed")).icon, "✕");
  assert.equal(duration(250), "250 ms");
  assert.equal(duration(8100), "8.1 s");
  assert.equal(duration(null), "");
  assert.equal(bytes(2048), "2 KB");
  assert.equal(bytes(3145728), "3.0 MB");
});

test("artwork progress shows n/total and bytes", () => {
  const view = stepView(step("artwork", "running", { done: 3, total: 12, bytes: 2097152 }));
  assert.equal(view.counter, "3/12 · 2.0 MB");
  assert.equal(view.progress, 0.25);
});

test("a failed step shows the plain cause, the hint and raw stderr under details, opened", () => {
  const problem = { title: "Deck asleep or offline", hint: "Wake the Steam Deck.", raw: "ssh: connect to host steamdeck.local port 22: Connection timed out" };
  const view = stepView(step("connect", "failed", { details: ["Host: deck@steamdeck.local"], problem }));
  assert.equal(view.summary, "Deck asleep or offline");
  assert.equal(view.hint, "Wake the Steam Deck.");
  assert.deepEqual(view.details, ["Host: deck@steamdeck.local", problem.raw]);
  assert.equal(view.open, true);
  const failed = run(["failed"], { outcome: "failed" });
  failed.steps[0].problem = problem;
  assert.equal(outcomeText(failed), "Deck asleep or offline");
});

test("cancel is offered only before Deck files are written", () => {
  assert.equal(canCancel(run(["done", "done", "running"])), true);
  assert.equal(canCancel(run(["done", "done", "done", "done", "running"])), false);
  assert.equal(canCancel(run(["done"], { outcome: "done" })), false);
  assert.equal(canCancel(null), false);
});

test("titles and outcomes", () => {
  assert.equal(runTitle(run([])), "Sync now · deck@steamdeck.local");
  assert.equal(outcomeText(run(["done", "running"])), "read…");
  assert.equal(outcomeText(run([], { outcome: "cancelled" })), "Cancelled between steps. Finished steps stay applied.");
  assert.equal(outcomeText({ ...run(["done", "done"]), kind: "test", outcome: "done", steps: [] }), "Connected");
});

test("the last run opens from the backend", async () => {
  tauri.reset();
  tauri.handle("deck_last_run", run(["done"], { outcome: "done" }));
  const { openLastRun } = await import("../ui/deck-run.js");
  await openLastRun();
  assert.equal(tauri.calls("deck_last_run").length, 1);
});
