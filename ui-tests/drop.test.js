import { tauri } from "./setup.js";
import test from "node:test";
import assert from "node:assert/strict";
import { hasFiles, findDropped, dropPlan } from "../ui/drop-model.js";

const hades = { name: "Hades", folder: "D:/Games/Hades", target: "D:/Games/Hades/x64/Hades.exe" };

test("only file drags show the Add to library overlay", () => {
  assert.equal(hasFiles(["Files"]), true);
  assert.equal(hasFiles(["text/plain", "application/x-fit-game"]), false);
  assert.equal(hasFiles(undefined), false);
});

test("a dropped folder or exe finds its game regardless of case and slashes", () => {
  assert.equal(findDropped([hades], { folder: "d:/games/hades/" }), hades);
  assert.equal(findDropped([hades], { folder: "D:/Games/Other", exe: "D:/Games/Hades/x64/HADES.exe" }), hades);
  assert.equal(findDropped([hades], { folder: "D:/Games/Celeste" }), null);
});

test("the plan adds what is missing, scans new folders and asks before outside paths", () => {
  assert.equal(dropPlan({ kind: "other" }).action, "reject");
  assert.equal(dropPlan({ kind: "missing" }).action, "locate");
  assert.equal(dropPlan({ kind: "dir", inside: false, folder: "E:/Elsewhere" }).action, "confirm-outside");
  assert.equal(dropPlan({ kind: "dir", inside: true }, null).action, "scan");
  assert.deepEqual(dropPlan({ kind: "dir", inside: true }, hades), { action: "add", target: "both" });
  assert.deepEqual(dropPlan({ kind: "dir", inside: true }, { ...hades, shortcut_id: 7 }), { action: "add", target: "vibepollo" });
  assert.equal(dropPlan({ kind: "dir", inside: true }, { ...hades, shortcut_id: 7, vibepollo: "added" }).action, "open");
  assert.equal(dropPlan({ kind: "dir", inside: true }, { name: "Odd", folder: "D:/Games/Odd", target: "" }).action, "choose");
});

test("dropping a known game folder runs the normal add flow", async () => {
  tauri.handle("settings_get", { gamesFolder: "D:/Games", coverSize: 150, showBadges: true, restartIdleSteam: true });
  tauri.handle("library_inspect_drop", { kind: "dir", folder: "D:/Games/Hades", exe: null, inside: true });
  tauri.handle("library_bulk_job", null);
  const { store } = await import("../ui/live.js");
  store.load({ seq: 1, games: [hades], log: [] });
  const { loadSettings } = await import("../ui/settings.js");
  await loadSettings();
  const { addDropped } = await import("../ui/drop.js");
  await addDropped({ name: "Hades", isDir: true });
  assert.deepEqual(tauri.calls("library_inspect_drop"), [{ name: "Hades" }]);
  const [job] = tauri.calls("library_bulk_job");
  assert.equal(job.add, true);
  assert.equal(job.target, "both");
  assert.deepEqual(job.keys, [hades.target]);
});
