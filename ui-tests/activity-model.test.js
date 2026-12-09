import "./setup.js";
import test from "node:test";
import assert from "node:assert/strict";
import { areaOf, toneOf, drawerEntries, unseenProblems, groupByDay, dayLabel, relativeTime, actionsFor, titleOf } from "../ui/activity-model.js";

const now = new Date(2026, 11, 8, 15, 0, 0);
const at = (days, hours = 0) => Math.floor(new Date(2026, 11, 8 - days, 12 + hours).getTime() / 1000);
const entries = [
  { time: at(0, 2), kind: "steam-added", game: "app:1", name: "Portal", message: "Added to Steam", detail: "", area: "game" },
  { time: at(0, 1), kind: "deck", game: null, message: "Synced to Steam Deck", detail: "2 added", area: "deck" },
  { time: at(1), kind: "error", game: null, message: "Steam Deck was not changed", detail: "Deck asleep or offline", area: "deck" },
  { time: at(1), kind: "error", game: null, message: "Could not read Vibepollo apps", detail: "401" },
  { time: at(3), kind: "collections", game: null, message: "Collections synced to Steam", detail: "" },
  { time: at(4), kind: "info", game: null, message: "Signed in to Vibepollo", detail: "" },
];

test("entries without an area infer one like the backend", () => {
  assert.deepEqual(entries.map(areaOf), ["game", "deck", "deck", "vibepollo", "collections", "vibepollo"]);
  assert.equal(areaOf({ kind: "cover", message: "Cover fixed" }), "covers");
  assert.equal(areaOf({ kind: "error", message: "Steam was not changed" }), "steam");
  assert.equal(areaOf({ kind: "error", message: "Scan stopped" }), "system");
  assert.equal(areaOf({ kind: "error", message: "Scan stopped", area: "bogus" }), "system");
});

test("the drawer lists recent problems first, hides info, and Show all lists the whole history newest first", () => {
  const log = [...entries].reverse();
  const nowSeconds = now.getTime() / 1000;
  const recent = drawerEntries(log, { now: nowSeconds }).map((entry) => entry.message);
  assert.deepEqual(recent.slice(0, 2), ["Steam Deck was not changed", "Could not read Vibepollo apps"]);
  assert.ok(!recent.includes("Signed in to Vibepollo"));
  assert.equal(recent.length, 5);
  const all = drawerEntries(log, { all: true, now: nowSeconds }).map((entry) => entry.message);
  assert.equal(all[0], "Added to Steam");
  assert.equal(all.length, 5);
  const many = Array.from({ length: 40 }, (_, index) => ({ time: at(0) + index, kind: "steam-added", game: "app:" + index, message: "Added to Steam" }));
  assert.equal(drawerEntries(many, { now: nowSeconds }).length, 15);
});

test("the clock button shows a dot only for problems newer than the last look", () => {
  const log = [...entries].reverse();
  assert.equal(unseenProblems(log, 0), true);
  assert.equal(unseenProblems(log, at(0, 2)), false);
  assert.equal(unseenProblems([{ time: at(0), kind: "steam-added", message: "Added to Steam" }], 0), false);
});

test("entries are grouped newest first under Today, Yesterday and a date", () => {
  const groups = groupByDay(entries.filter((entry) => entry.kind !== "info"), now);
  assert.deepEqual(groups.map((group) => group.label).slice(0, 2), ["Today", "Yesterday"]);
  assert.equal(groups.length, 3);
  assert.deepEqual(groups[0].entries.map((entry) => entry.message), ["Added to Steam", "Synced to Steam Deck"]);
  assert.equal(groups[1].entries.length, 2);
  assert.notEqual(dayLabel(at(3), now), "Yesterday");
});

test("relative times read naturally", () => {
  const seconds = Math.floor(now.getTime() / 1000);
  assert.equal(relativeTime(seconds - 20, now), "Just now");
  assert.equal(relativeTime(seconds - 300, now), "5 min ago");
  assert.equal(relativeTime(seconds - 7200, now), "2 h ago");
});

test("quick actions fit the entry", () => {
  const ids = (entry) => actionsFor(entry).map((action) => action.id);
  assert.deepEqual(ids(entries[0]), ["open-game"]);
  assert.deepEqual(ids(entries[1]), ["view-steps"]);
  assert.deepEqual(ids(entries[2]), ["view-steps", "retry-deck"]);
  assert.deepEqual(ids(entries[3]), ["retry-vibepollo"]);
  assert.deepEqual(ids(entries[4]), []);
  assert.equal(toneOf(entries[2]), "bad");
  assert.equal(titleOf(entries[0]), "Portal · Added to Steam on this PC");
});

test("only events from right now become toasts, at most two, errors stay", async () => {
  const { freshEntries, toastLifetime, TOAST_LIMIT } = await import("../ui/activity-model.js");
  const now = 1_000_000;
  const entries = [
    { kind: "steam-added", time: now - 7200, message: "old" },
    { kind: "info", time: now - 2, message: "noise" },
    { kind: "deck", time: now - 3, message: "fresh" },
  ];
  assert.deepEqual(freshEntries(entries, null, now), []);
  assert.deepEqual(freshEntries(entries, 0, now).map((entry) => entry.message), ["fresh"]);
  assert.deepEqual(freshEntries(entries, now - 1, now), []);
  assert.equal(TOAST_LIMIT, 2);
  assert.equal(toastLifetime("good"), 5000);
  assert.equal(toastLifetime("bad"), null);
});

test("Activity and toasts use plain words and keep jargon out of titles", async () => {
  const { plain, PLACES } = await import("../ui/words.js");
  assert.equal(plain("Added to Vibepollo"), "Now streams to TV & Deck");
  assert.equal(plain("Removed from Vibepollo"), "No longer streams to TV & Deck");
  assert.equal(plain("Steam capsule restored"), "Cover restored in Steam");
  assert.equal(plain("Steam Deck sync finished · 2 shortcuts written"), "Deck update finished · 2 games written");
  assert.equal(titleOf({ name: "Hades", message: "Added to Vibepollo" }), "Hades · Now streams to TV & Deck");
  assert.deepEqual(Object.values(PLACES), ["On my PC", "Streams to TV & Deck", "On the Deck"]);
  for (const text of Object.values(PLACES)) assert.doesNotMatch(text, /shortcut|capsule|image-path|appid/i);
});
