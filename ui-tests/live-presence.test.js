import { test } from "node:test";
import assert from "node:assert/strict";
import { presenceChanges, createGate, freshEntries, entryKey } from "../ui/activity-model.js";

test("presence speaks only on a real change, never at start", () => {
  assert.deepEqual(presenceChanges({ deckOnline: null }, { deckOnline: true }), []);
  assert.deepEqual(presenceChanges({ deckOnline: true }, { deckOnline: true }), []);
  assert.deepEqual(presenceChanges({ deckOnline: true }, { deckOnline: false }).map((item) => item.text), ["Steam Deck went offline"]);
  assert.deepEqual(presenceChanges({ networkOnline: false, vibepolloUp: true }, { networkOnline: true, vibepolloUp: false }).map((item) => item.key), ["presence|vibepolloUp|off", "presence|networkOnline|on"]);
});

test("the same message twice in the window is one notification", () => {
  const gate = createGate(10000);
  assert.equal(gate("a", 0), "new");
  assert.equal(gate("a", 500), "repeat");
  assert.equal(gate("b", 600), "new");
  assert.equal(gate("a", 20000), "new");
});

test("an activity entry is toasted once even if it arrives twice or in the same second", () => {
  const now = 1000;
  const one = { time: 990, kind: "deck-failed", message: "x" };
  const two = { time: 990, kind: "steam-added", message: "y" };
  const shown = new Set([entryKey(one)]);
  assert.deepEqual(freshEntries([one, two, one], 990, now, shown), [two]);
});
