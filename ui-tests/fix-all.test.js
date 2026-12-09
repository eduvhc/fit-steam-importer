import test from "node:test";
import assert from "node:assert/strict";
import { fixPlan, setStatus, toggleSkip, nextStep, fixSummary } from "../ui/fix-all-model.js";

const games = [
  { name: "Broken", app_id: 1, vibepollo: "synced", deck: true, cover_issue: "Vibepollo has no cover" },
  { name: "Unstreamed", shortcut_id: 7, target: "D:/U/u.exe", vibepollo: null, cover: "u.png" },
  { name: "Ready", app_id: 2, vibepollo: "added", deck: true },
  { name: "Folder only", target: "D:/F/f.exe" },
];

test("the plan fixes covers, adds missing Vibepollo entries, then updates the Deck", () => {
  const plan = fixPlan(games, { deckEnabled: true });
  assert.deepEqual(plan.map((step) => step.kind), ["cover", "stream", "deck"]);
  assert.equal(plan[0].key, "app:1");
  assert.equal(plan[1].key, "D:/U/u.exe");
  assert.ok(plan.every((step) => step.status === "pending"));
});

test("no Deck step when Deck sync is off or nothing changes there", () => {
  assert.ok(!fixPlan(games, { deckEnabled: false }).some((step) => step.kind === "deck"));
  assert.deepEqual(fixPlan([games[2]], { deckEnabled: true }), []);
});

test("excluded games do not count as Deck changes", () => {
  const plan = fixPlan([{ name: "Off", app_id: 3, vibepollo: "added", deck: false }], { deckEnabled: true, excluded: ["app:3"] });
  assert.deepEqual(plan, []);
});

test("skipping is per item and only before it runs", () => {
  let steps = fixPlan(games, { deckEnabled: true });
  steps = toggleSkip(steps, steps[1].id);
  assert.equal(steps[1].status, "skipped");
  steps = setStatus(steps, steps[0].id, "done");
  assert.equal(nextStep(steps).kind, "deck");
  assert.equal(toggleSkip(steps, steps[0].id)[0].status, "done");
  steps = toggleSkip(steps, steps[1].id);
  assert.equal(nextStep(steps).kind, "stream");
});

test("the summary counts fixed, failed and skipped", () => {
  let steps = fixPlan(games, { deckEnabled: true });
  steps = setStatus(steps, steps[0].id, "done");
  steps = setStatus(steps, steps[1].id, "failed", "boom");
  steps = toggleSkip(steps, steps[2].id);
  assert.equal(fixSummary(steps), "1 fixed · 1 failed · 1 skipped");
  assert.equal(fixSummary([]), "Nothing to fix");
});

test("a placeholder or blank cover gets a Find artwork step", () => {
  const plan = fixPlan([{ name: "Ready", app_id: 2, vibepollo: "added", cover: "x" }, { name: "Blank", app_id: 3, vibepollo: "added", cover: "y" }, { name: "Bare", shortcut_id: 9, target: "D:/B/b.exe", vibepollo: "added" }], { blank: ["app:3"] });
  assert.deepEqual(plan.map((step) => [step.kind, step.title]), [["artwork", "Find artwork for Blank"], ["artwork", "Find artwork for Bare"]]);
});
