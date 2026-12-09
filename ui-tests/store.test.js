import test from "node:test";
import assert from "node:assert/strict";
import { fromSnapshot, reduce, createStore } from "../ui/store.js";

const portal = { name: "Portal", app_id: 1 };
const hades = { name: "Hades", target: "D:/Hades/Hades.exe" };
const base = () => fromSnapshot({ seq: 5, games: [portal, hades], log: [{ message: "one" }], busy: false });

test("a snapshot becomes the starting state", () => {
  const state = base();
  assert.equal(state.seq, 5);
  assert.equal(state.games.length, 2);
  assert.equal(state.busy, false);
  assert.equal(state.changed.all, true);
});

test("an updated game replaces only that game", () => {
  const state = base();
  const next = reduce(state, { seq: 6, upsert: [{ ...hades, vibepollo: "added" }] });
  assert.equal(next.games[0], state.games[0]);
  assert.equal(next.games[1].vibepollo, "added");
  assert.deepEqual([...next.changed.games], ["D:/Hades/Hades.exe"]);
  assert.equal(next.log, state.log);
});

test("an added game lands at the end unless an order is sent", () => {
  const added = { name: "Celeste", app_id: 3 };
  assert.deepEqual(reduce(base(), { seq: 6, upsert: [added] }).games.map((game) => game.name), ["Portal", "Hades", "Celeste"]);
  const ordered = reduce(base(), { seq: 6, upsert: [added], order: ["app:3", "app:1", "D:/Hades/Hades.exe"] });
  assert.deepEqual(ordered.games.map((game) => game.name), ["Celeste", "Portal", "Hades"]);
});

test("a removed game disappears", () => {
  const next = reduce(base(), { seq: 6, remove: ["app:1"] });
  assert.deepEqual(next.games.map((game) => game.name), ["Hades"]);
  assert.ok(next.changed.games.has("app:1"));
});

test("status changes busy, progress, prompt and the Deck chip", () => {
  const next = reduce(base(), { seq: 6, status: { busy: true, progress: { label: "Scanning", done: 1, total: 4 }, deck_online: true, vibepollo_apps: 12 } });
  assert.equal(next.busy, true);
  assert.equal(next.progress.total, 4);
  assert.equal(next.deckOnline, true);
  assert.equal(next.vibepolloApps, 12);
  assert.equal(next.games.length, 2);
  assert.equal(next.changed.status, true);
});

test("activity is appended or reset", () => {
  const appended = reduce(base(), { seq: 6, append: [{ message: "two" }] });
  assert.deepEqual(appended.log.map((entry) => entry.message), ["one", "two"]);
  const reset = reduce(appended, { seq: 7, reset: [] });
  assert.deepEqual(reset.log, []);
});

test("stale deltas from before the snapshot are ignored", () => {
  const state = base();
  assert.equal(reduce(state, { seq: 5, remove: ["app:1"] }), state);
  assert.equal(reduce(state, { seq: 3, upsert: [{ ...portal, name: "Old" }] }), state);
});

test("optimistic changes show at once and roll back on failure", async () => {
  const store = createStore(base());
  const seen = [];
  store.subscribe((state) => seen.push(state.games[0].name));
  await assert.rejects(store.optimistic("app:1", { name: "Renamed" }, async () => {
    assert.equal(store.get().games[0].name, "Renamed");
    throw new Error("nope");
  }));
  assert.equal(store.get().games[0].name, "Portal");
  assert.deepEqual(seen, ["Renamed", "Portal"]);
  await store.optimistic("app:1", { name: "Kept" }, async () => {});
  assert.equal(store.get().games[0].name, "Kept");
});

test("the Deck chip shows online, offline, updating and waiting", async () => {
  const { deckChip } = await import("../ui/store.js");
  const state = fromSnapshot({ games: [] });
  assert.equal(deckChip(state, { deckEnabled: false }), null);
  assert.equal(deckChip(state, { deckEnabled: true }), null);
  assert.equal(deckChip({ ...state, deckOnline: true }, { deckEnabled: true }).text, "Deck online");
  assert.equal(deckChip({ ...state, deckOnline: false }, { deckEnabled: true }).tone, "off");
  assert.equal(deckChip({ ...state, deckOnline: true, busy: true, progress: { label: "Writing to the Steam Deck" } }, { deckEnabled: true }).tone, "busy");
  assert.equal(deckChip({ ...state, deckOnline: true, deckNote: "A game is running on the Deck · the update waits" }, { deckEnabled: true }).tone, "wait");
  const status = reduce(state, { seq: 2, status: { deck_online: true, deck_note: "waits" } });
  assert.equal(status.deckNote, "waits");
});
