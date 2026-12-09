import { tauri } from "./setup.js";
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { GAME_ACTIONS, CARD_ACTIONS, gameActionItems } from "../ui/palette-model.js";

const ui = new URL("../ui/", import.meta.url);
const sources = readdirSync(ui).filter((name) => /\.(js|html|css)$/.test(name)).map((name) => [name, readFileSync(new URL(name, ui), "utf8")]);

test("no ⋯ button or overflow menu exists anywhere in the UI", () => {
  for (const [name, text] of sources) {
    assert.doesNotMatch(text, /⋯|\u22ef|more-menu|more-actions|overflow-menu|more-dots|split-arrow|"More actions/, name);
  }
});

test("every former ⋯ action is still reachable from right-click and Ctrl+K", () => {
  const html = sources.find(([name]) => name === "index.html")[1];
  const menu = [...html.matchAll(/data-action="([a-z-]+)"/g)].map((match) => match[1]);
  const palette = GAME_ACTIONS.map(([id]) => id);
  for (const id of ["test", "admin", "rename", "artwork", "explorer", "copy", "executable", "uninstall", "deck-sync", "remove-steam", "remove-vibepollo", "remove-both"]) {
    assert.ok(menu.includes(id), "right-click has " + id);
    assert.ok(palette.includes(id), "Ctrl+K has " + id);
  }
  assert.deepEqual(CARD_ACTIONS.map((item) => item.label), ["Steam Deck: Test connection", "Steam Deck: Last sync", "Vibepollo: Sign out", "SteamGridDB: Remove key"]);
  const local = gameActionItems({ name: "Hades", shortcut_id: 7, target: "D:\Games\Hades\Hades.exe", vibepollo: "added" }).map((item) => item.label);
  assert.ok(local.includes("Hades: Uninstall…") && local.includes("Hades: Remove from Steam") && !local.includes("Hades: Add to Steam"));
  const steam = gameActionItems({ name: "Portal", app_id: 620, vibepollo: "synced" }).map((item) => item.label);
  assert.ok(!steam.some((label) => /Uninstall|Rename|Remove from Steam/.test(label)) && steam.includes("Portal: Test launch"));
  assert.deepEqual(gameActionItems(null), []);
});

tauri.handle("get_settings", {});
const { removeChoices } = await import("../ui/game-menu.js");

test("Remove… offers only what applies, Uninstall for one non-Steam game", () => {
  const hades = { name: "Hades", shortcut_id: 7, target: "D:\Games\Hades\Hades.exe", vibepollo: "added" };
  const portal = { name: "Portal", app_id: 620, vibepollo: "synced" };
  assert.deepEqual(removeChoices([hades], { deckEnabled: true }).map((item) => item.label), ["Remove from Steam", "Stop streaming", "Remove from Steam and streaming", "Don’t sync to Deck", "Uninstall…"]);
  assert.deepEqual(removeChoices([portal]).map((item) => item.id), []);
  assert.deepEqual(removeChoices([hades], { idle: false, deckEnabled: true, excluded: ["D:\Games\Hades\Hades.exe"] }), []);
});
