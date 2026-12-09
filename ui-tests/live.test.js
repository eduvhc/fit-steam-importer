import { tauri } from "./setup.js";
import test from "node:test";
import assert from "node:assert/strict";

const { startLive, store, DELTA_CHANNEL, statusText } = await import("../ui/live.js");

const tick = () => new Promise((resolve) => setTimeout(resolve, 5));

test("the UI loads one snapshot, then only applies pushed changes", async () => {
  tauri.handle("library_snapshot", { seq: 1, games: [{ name: "Portal", app_id: 1 }], log: [], busy: false });
  tauri.handle("library_job", null);
  const painted = [];
  await startLive((state) => painted.push(state));
  await tick();
  for (let index = 0; index < 50; index++) {
    tauri.emit(DELTA_CHANNEL, { seq: 2 + index, upsert: [{ name: "Portal " + index, app_id: 1 }] });
  }
  tauri.emit(DELTA_CHANNEL, { seq: 60, upsert: [{ name: "Hades", target: "D:/Hades.exe" }], append: [{ message: "Added to Steam" }] });
  await tick();
  assert.equal(tauri.calls("library_snapshot").length, 1);
  assert.equal(tauri.calls("library_revision").length, 0);
  assert.deepEqual(store.get().games.map((game) => game.name), ["Portal 49", "Hades"]);
  assert.equal(store.get().log.length, 1);
  assert.ok(painted.length >= 1 && painted.length < 10, "paints are batched per frame, got " + painted.length);
});

test("the status line follows the store", () => {
  assert.equal(statusText({ waiting: true, games: [] }), "Waiting for Steam…");
  assert.equal(statusText({ busy: true, games: [] }), "Working…");
  assert.equal(statusText({ outcome: 1, games: [] }), "Check recent activity for details");
  assert.equal(statusText({ games: [] }), "No games found");
  assert.equal(statusText({ games: [{}] }), "In sync");
});
