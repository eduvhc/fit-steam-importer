import test from "node:test";
import assert from "node:assert/strict";
import { statusState, availability, badgeStack, stackLayout, gridView, attentionText } from "../ui/home-model.js";

const ready = { key: "app:1", name: "Portal", app_id: 1, vibepollo: "synced", deck: true };
const shortcut = { key: "D:/Hades", name: "Hades", shortcut_id: 7, vibepollo: null };
const fresh = { key: "D:/New", name: "New" };
const review = { key: "D:/Odd", name: "Odd", status: "Needs review" };
const broken = { ...ready, key: "app:2", name: "Broken", cover_issue: "Vibepollo has no cover" };

test("status states map from Steam, Vibepollo and problems", () => {
  assert.deepEqual([ready, shortcut, fresh, review, broken].map(statusState), ["ready", "partial", "new", "attention", "attention"]);
  assert.equal(statusState({ name: "x", vibepollo: "added" }), "partial");
});

test("availability runs PC Steam, Vibepollo, Steam Deck with the Deck toggle on its row", () => {
  const steps = availability(ready, { deckEnabled: true });
  assert.deepEqual(steps.map((step) => [step.id, step.state]), [["steam", "done"], ["vibepollo", "done"], ["deck", "done"]]);
  assert.deepEqual(steps[2].toggle, { on: true });
  assert.deepEqual(availability(shortcut, { deckEnabled: true }).map((step) => step.state), ["done", "todo", "waiting"]);
  assert.equal(availability(shortcut, { deckEnabled: true })[2].toggle, null);
  assert.deepEqual(availability(fresh).map((step) => step.state), ["todo", "waiting", "off"]);
  const excluded = availability(ready, { deckEnabled: true, excluded: true })[2];
  assert.deepEqual([excluded.state, excluded.toggle], ["off", { on: false }]);
  const pending = availability({ ...ready, deck: false }, { deckEnabled: true })[2];
  assert.deepEqual([pending.state, pending.detail], ["todo", "Added on the next Deck update"]);
});

test("badges show only exceptions, attention first, and nothing for a game that is everywhere", () => {
  assert.deepEqual(badgeStack(ready), []);
  assert.deepEqual(badgeStack({ ...ready, deck: true }, { deckEnabled: true }), []);
  assert.deepEqual(badgeStack({ ...ready, deck: false }, { deckEnabled: true }).map((item) => item.label), ["Not on the Deck yet"]);
  assert.deepEqual(badgeStack({ ...ready, deck_excluded: true }, { deckEnabled: true }), []);
  assert.deepEqual(badgeStack(fresh).map((item) => item.label), ["Not in Steam", "Not streaming"]);
  assert.equal(badgeStack(broken, { deckEnabled: true })[0].id, "attention");
});

test("the badge stack always fits inside the cover", () => {
  for (const height of [60, 90, 120, 150, 225, 400])
    for (let count = 0; count <= 6; count += 1) {
      const { shown, more } = stackLayout(count, { height });
      const used = shown + (more ? 1 : 0);
      assert.equal(shown + more, count);
      assert.ok(used * 22 + Math.max(0, used - 1) * 4 <= height - 12, `height ${height} count ${count}`);
    }
  assert.deepEqual(stackLayout(4, { height: 225 }), { shown: 4, more: 0 });
  assert.deepEqual(stackLayout(4, { height: 60 }), { shown: 1, more: 3 });
});

test("the main view is one grid with an attention count instead of extra sections", () => {
  const games = [shortcut, ready, review, fresh];
  const result = gridView(games);
  assert.deepEqual(result.games.map((game) => game.name), ["Hades", "New", "Odd", "Portal"]);
  assert.equal(result.attention, 1);
  assert.equal(result.empty, null);
  assert.equal(attentionText(1), "1 game needs attention");
  assert.equal(attentionText(3), "3 games need attention");
  assert.equal(attentionText(0), "");
});

test("search, sort, a collection and its own order narrow the grid", () => {
  const games = [shortcut, ready, review, fresh];
  assert.deepEqual(gridView(games, { query: "po" }).games.map((game) => game.name), ["Portal"]);
  assert.deepEqual(gridView(games, { order: (list) => [...list].reverse(), sort: "name" }).games.map((game) => game.name), ["New", "Odd", "Portal", "Hades"]);
  assert.deepEqual(gridView(games, { sort: "status" }).games.map((game) => game.name), ["Odd", "New", "Hades", "Portal"]);
  const local = gridView(games, { inCollection: (game) => game.app_id == null });
  assert.deepEqual(local.games.map((game) => game.name), ["Hades", "New", "Odd"]);
  assert.equal(gridView(games, { query: "zzz" }).empty.title, "No games match");
  assert.equal(gridView([]).empty.title, "No games here yet");
});

test("the main button is the useful next step, never a removal", async () => {
  const { primaryAction } = await import("../ui/home-model.js");
  assert.deepEqual(primaryAction(broken), { id: "fix-cover", label: "Fix cover", tone: "warn" });
  assert.equal(primaryAction(review).id, "executable");
  assert.deepEqual(primaryAction(shortcut, { addTarget: "vibepollo" }), { id: "add", target: "vibepollo", label: "Stream to TV & Deck" });
  assert.equal(primaryAction({ ...fresh, target: "D:/New/new.exe", status: "Ready to test" }, { addTarget: "both" }).label, "Add to Steam & stream");
  assert.equal(primaryAction({ ...shortcut, vibepollo: "added" }).label, "Test launch");
  assert.equal(primaryAction(ready).id, "artwork");
  assert.equal(primaryAction(null), null);
  for (const game of [ready, shortcut, fresh, review, broken]) assert.doesNotMatch(primaryAction(game, { addTarget: null })?.label || "", /Remove|Uninstall/);
});

test("steps offer the next action and put removals last as danger", async () => {
  const { stepActions, availability, STEP_STATUS, badgeLegend, badgeStack } = await import("../ui/home-model.js");
  const [steam, vibepollo, deck] = availability(shortcut, { deckEnabled: true });
  assert.deepEqual(stepActions(steam, shortcut, { deckEnabled: true }), [{ id: "remove-steam", label: "Remove from Steam", danger: true }]);
  assert.deepEqual(stepActions(vibepollo, shortcut, { deckEnabled: true }).map((item) => item.id), ["add-vibepollo"]);
  assert.deepEqual(stepActions(deck, shortcut, { deckEnabled: true }), []);
  assert.deepEqual(stepActions(availability(ready)[2], ready).map((item) => item.id), ["deck-settings"]);
  assert.deepEqual(stepActions(availability(ready, { deckEnabled: true })[1], ready, { deckEnabled: true }), []);
  assert.deepEqual(stepActions(availability(fresh)[0], fresh).map((item) => item.id), ["add-steam"]);
  assert.equal(STEP_STATUS.done.icon, "good");
  assert.equal(STEP_STATUS.todo.icon, "attention");
  assert.match(badgeLegend(badgeStack(broken, { deckEnabled: true })), /^Needs attention/);
  assert.equal(badgeLegend([]), "Ready everywhere");
});

test("arrow keys move through the cover grid by row and column", async () => {
  const { gridStep } = await import("../ui/home-model.js");
  const boxes = [0, 1, 2, 3, 4, 5, 6].map((index) => ({ left: (index % 3) * 100, top: Math.floor(index / 3) * 200 }));
  assert.equal(gridStep(boxes, 0, "ArrowRight"), 1);
  assert.equal(gridStep(boxes, 0, "ArrowLeft"), 0);
  assert.equal(gridStep(boxes, 1, "ArrowDown"), 4);
  assert.equal(gridStep(boxes, 5, "ArrowDown"), 6);
  assert.equal(gridStep(boxes, 4, "ArrowUp"), 1);
  assert.equal(gridStep(boxes, 6, "ArrowDown"), 6);
});

test("a game removed from Vibepollo but still on the Deck says it leaves on the next sync", () => {
  const steps = availability({ ...shortcut, deck: true }, { deckEnabled: true });
  const deck = steps.find((step) => step.id === "deck");
  assert.equal(deck.state, "todo");
  assert.match(deck.detail, /Leaves with the next update/);
  assert.equal(availability(shortcut, { deckEnabled: true }).find((step) => step.id === "deck").state, "waiting");
});
