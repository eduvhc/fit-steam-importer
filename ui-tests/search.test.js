import test from "node:test";
import assert from "node:assert/strict";
import { searchGroups, flatResults, moveActive } from "../ui/search-model.js";

const games = [{ key: "a", name: "Portal 2" }, { key: "b", name: "Hades" }, { key: "c", name: "Deck Builder Saga" }];
const settings = [
  { page: "deck", pageName: "Steam Deck", name: "Deck address", description: "Host name or IP of the Deck." },
  { page: "about", pageName: "About & logs", name: "Check for updates", description: "Fit also checks quietly once a day." },
  { page: "library", pageName: "Library", name: "Cover size", description: "How big covers are." },
];

test("games come first, then settings, under their own headings", () => {
  const groups = searchGroups("deck", games, settings);
  assert.deepEqual(groups.map((group) => group.title), ["Games", "Settings"]);
  assert.deepEqual(groups[0].items.map((item) => item.key), ["c"]);
  assert.equal(groups[1].items[0].label, "Deck address");
  assert.equal(groups[1].items[0].page, "deck");
});

test("settings match by name or page and every word must match", () => {
  assert.deepEqual(flatResults(searchGroups("updates", games, settings)).map((item) => item.label), ["Check for updates"]);
  assert.deepEqual(flatResults(searchGroups("cover size", games, settings)).map((item) => item.label), ["Cover size"]);
  assert.deepEqual(searchGroups("cover zzz", games, settings), []);
  assert.deepEqual(searchGroups("   ", games, settings), []);
});

test("a group with no matches is left out", () => {
  assert.deepEqual(searchGroups("hades", games, settings).map((group) => group.title), ["Games"]);
});

test("keyboard moves through both groups and stops at the ends", () => {
  assert.equal(moveActive(-1, 3, 1), 0);
  assert.equal(moveActive(-1, 3, -1), 2);
  assert.equal(moveActive(2, 3, 1), 2);
  assert.equal(moveActive(0, 3, -1), 0);
  assert.equal(moveActive(0, 0, 1), -1);
});
