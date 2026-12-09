import test from "node:test";
import assert from "node:assert/strict";
import { BITS, GROUPS, ALL, PRESETS, has, toggle, presetOf, lastSeen, validMode, summary, sortClients } from "../ui/clients-model.js";

test("permission bits match Vibepollo and the Rust constants", () => {
  assert.equal(ALL, 119480064);
  assert.equal(PRESETS.full, ALL);
  assert.equal(PRESETS.streaming, 117448448);
  assert.equal(PRESETS.streaming & (BITS.clipboardSet | BITS.clipboardRead | BITS.serverCommand | BITS.fileUpload | BITS.fileDownload), 0);
});

test("every permission appears in exactly one group with a one-line description", () => {
  const names = GROUPS.flatMap((group) => group.items.map(([name]) => name));
  assert.deepEqual([...names].sort(), Object.keys(BITS).sort());
  assert.deepEqual(GROUPS.map((group) => group.title), ["Actions", "Operations", "Inputs"]);
  for (const group of GROUPS)
    for (const [, label, note] of group.items) {
      assert.ok(label.length > 0);
      assert.ok(note.endsWith(".") && !note.includes("\n"), note);
    }
});

test("toggling a permission only changes that bit and never adds unknown bits", () => {
  const perm = PRESETS.streaming;
  const withClipboard = toggle(perm, "clipboardRead", true);
  assert.equal(withClipboard, perm | BITS.clipboardRead);
  assert.ok(has(withClipboard, "clipboardRead"));
  assert.equal(toggle(withClipboard, "clipboardRead", false), perm);
  assert.equal(toggle(perm | 1, "mouse", true), perm);
  assert.equal(toggle(ALL, "launch", false), ALL - BITS.launch);
});

test("presets are recognised from the permission value", () => {
  assert.equal(presetOf(PRESETS.streaming), "streaming");
  assert.equal(presetOf(ALL), "full");
  assert.equal(presetOf(ALL | 7), "full");
  assert.equal(presetOf(BITS.list), null);
  assert.equal(summary({ perm: PRESETS.streaming }), "Game streaming (recommended)");
  assert.equal(summary({ perm: BITS.list | BITS.view }), "Custom · 2 of 13 permissions");
  assert.equal(summary({ perm: 0 }), "No permissions");
});

test("last seen reads naturally", () => {
  const now = Date.UTC(2026, 11, 7, 20, 0);
  assert.equal(lastSeen({ connected: true, lastSeen: 1 }, now), "Online now");
  assert.equal(lastSeen({ connected: false, lastSeen: null }, now), "Never");
  assert.equal(lastSeen({ connected: false, lastSeen: now - 20000 }, now), "Just now");
  assert.equal(lastSeen({ connected: false, lastSeen: now - 60000 }, now), "1 minute ago");
  assert.equal(lastSeen({ connected: false, lastSeen: now - 3 * 3600000 }, now), "3 hours ago");
  assert.equal(lastSeen({ connected: false, lastSeen: now - 2 * 86400000 }, now), "2 days ago");
});

test("display modes are validated like the backend", () => {
  for (const mode of ["", "  ", "1920x1080", "1920x1080x60", "1280x800x59.94"]) assert.ok(validMode(mode), mode);
  for (const mode of ["big", "1920", "1920x", "1920x1080x60x1", "1920×1080"]) assert.ok(!validMode(mode), mode);
});

test("online clients come first, then the most recently seen", () => {
  const list = [
    { name: "Old", connected: false, lastSeen: 1 },
    { name: "TV Sony Bravia", connected: false, lastSeen: 5 },
    { name: "Steam Deck OLED", connected: true, lastSeen: 2 },
  ];
  assert.deepEqual(sortClients(list).map((client) => client.name), ["Steam Deck OLED", "TV Sony Bravia", "Old"]);
  assert.equal(list[0].name, "Old");
});

test("a device row has one action and plain words", async () => {
  const { rowView } = await import("../ui/clients-model.js");
  const now = 1_800_000_000_000;
  const tv = rowView({ uuid: "a", name: "TV", connected: false, lastSeen: now - 3 * 3600000, perm: PRESETS.streaming }, now);
  assert.deepEqual(tv.actions, ["manage"]);
  assert.equal(tv.status, "Offline · seen 3 hours ago");
  assert.equal(tv.access, "Game streaming");
  assert.equal(rowView({ name: "Deck", connected: true, perm: ALL }, now).access, "Full access");
  assert.equal(rowView({ name: "Deck", connected: true, perm: BITS.list }, now).access, "Custom");
  assert.equal(rowView({ name: "Deck", connected: true, perm: ALL }, now).status, "Online");
});

test("the device sheet offers two access cards, a collapsed Customize and a confirmed Unpair", async () => {
  const { sheetView } = await import("../ui/clients-model.js");
  const view = sheetView({ uuid: "a", name: "TV", perm: PRESETS.full, displayMode: "", allowClientCommands: false });
  assert.deepEqual(view.choices, ["streaming", "full"]);
  assert.equal(view.access, "full");
  assert.equal(view.customizeOpen, false);
  assert.deepEqual(view.sections, ["Access", "Customize", "Display", "Device"]);
  for (const key of [...Object.keys(BITS), "allowClientCommands"]) assert.ok(view.customize.includes(key), key);
  assert.ok(!view.customize.includes("displayMode"), "the screen mode is not mixed with permissions");
  assert.deepEqual(view.display, ["displayMode"]);
  assert.equal(view.displayOpen, false);
  assert.deepEqual(view.device, ["name", "unpair"]);
  assert.equal(view.danger, "Unpair");
  assert.equal(view.unpairConfirm, true);
  assert.equal(sheetView({ name: "x", perm: BITS.list }).access, "custom");
});
