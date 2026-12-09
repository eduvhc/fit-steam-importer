import { tauri } from "./setup.js";
import test from "node:test";
import assert from "node:assert/strict";

tauri.handle("get_settings", { gamesFolder: "D:\\Games", coverSize: 150, showBadges: true, deckEnabled: true });
const { loadSettings } = await import("../ui/settings.js");
const { resolvePage } = await import("../ui/settings-model.js");
const { destinations, coverState, summary, attention } = await import("../ui/status.js");
const { offered, preferred } = await import("../ui/game-menu.js");
await loadSettings();

const steamGame = { name: "Portal", app_id: 400, vibepollo: "synced", deck: true };
const shortcut = { name: "Hades", shortcut_id: 7, store_id: 1145360, target: "D:\\Games\\Hades\\Hades.exe", vibepollo: null };
const fresh = { name: "New", store_id: 5, target: "D:\\Games\\New\\New.exe", status: "Ready to test" };
const review = { name: "Odd", target: "", status: "Needs review", note: "Multiple likely launchers." };

test("destinations describe Steam, Vibepollo and the Deck", () => {
  assert.deepEqual(
    destinations(steamGame).map((item) => [item.id, item.on, item.state]),
    [["steam", true, "In the Steam library"], ["stream", true, "Ready · set up by Vibepollo"], ["deck", true, "In the Deck library"]],
  );
  assert.deepEqual(destinations(shortcut).map((item) => item.state), ["Added to Steam", "Not set up yet", "Not on the Deck"]);
  assert.equal(coverState(steamGame), "full");
  assert.equal(coverState(shortcut), "partial");
  assert.equal(coverState(fresh), "none");
});

test("attention explains problems and the summary includes it", () => {
  assert.equal(attention(review), "Multiple likely launchers.");
  assert.equal(attention({ ...steamGame, cover_issue: "Vibepollo has no cover" }), "The streaming cover is missing");
  assert.equal(attention(steamGame), null);
  assert.match(summary(review), /Needs attention: Multiple likely launchers\.$/);
});

test("Add and Remove only offer what can apply to the selection", () => {
  assert.deepEqual(offered([steamGame], true), []);
  assert.deepEqual(offered([steamGame], false), []);
  assert.deepEqual(offered([fresh], true), ["steam", "vibepollo", "both"]);
  assert.equal(preferred([fresh], true), "both");
  assert.deepEqual(offered([shortcut], true), ["vibepollo"]);
  assert.deepEqual(offered([shortcut], false), ["steam"]);
  assert.deepEqual(offered([{ ...shortcut, vibepollo: "added" }], false), ["steam", "vibepollo", "both"]);
  assert.deepEqual(offered([review], true), []);
  assert.equal(preferred([review], true), undefined);
});

test("old Settings panel names open the page that now holds them", () => {
  assert.equal(resolvePage("clients"), "streaming");
  assert.equal(resolvePage("covers"), "library");
});
