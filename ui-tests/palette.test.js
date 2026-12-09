import test from "node:test";
import assert from "node:assert/strict";
import { fuzzyScore, rankItems, actionItems } from "../ui/palette-model.js";

const games = ["Assassin's Creed Black Flag Resynced", "Grand Theft Auto V", "Hades", "METAL GEAR SOLID", "Stellar Blade"].map((label) => ({ id: label, kind: "game", label }));
const all = [...actionItems(), ...games];

test("fuzzy matching finds letters in order and prefers word starts and prefixes", () => {
  assert.equal(fuzzyScore("xyz", "Hades"), -1);
  assert.ok(fuzzyScore("hds", "Hades") > 0);
  assert.ok(fuzzyScore("gta", "Grand Theft Auto V") > fuzzyScore("gta", "Stellar Blade with gta in it".slice(0, 13)));
  assert.ok(fuzzyScore("had", "Hades") > fuzzyScore("had", "Black Shadow"));
});

test("ranking puts the best match first and covers games and actions", () => {
  assert.equal(rankItems("mgs", all)[0].label, "METAL GEAR SOLID");
  assert.equal(rankItems("acbf", all)[0].label, "Assassin's Creed Black Flag Resynced");
  assert.equal(rankItems("sync deck", all)[0].id, "deck-sync");
  assert.equal(rankItems("fix all", all)[0].id, "fix-all");
  assert.equal(rankItems("stream", all)[0].id, "settings:streaming");
  assert.deepEqual(rankItems("zzzz", all), []);
});

test("with no query actions come first and the list is capped", () => {
  const ranked = rankItems("", all, 8);
  assert.equal(ranked.length, 8);
  assert.ok(ranked.every((item) => item.kind === "action"));
});

test("every action the palette offers has a label and an id", () => {
  const ids = actionItems().map((item) => item.id);
  for (const id of ["deck-sync", "fix-all", "troubleshoot", "report", "scan", "activity", "settings:overview", "settings:about"]) assert.ok(ids.includes(id), id);
  assert.equal(new Set(ids).size, ids.length);
});
