import "./setup.js";
import test from "node:test";
import assert from "node:assert/strict";
import { itemRows, leftoverRows, total, confirmText } from "../ui/uninstall-model.js";

const plan = {
  game: "Hades",
  total: 5242880,
  items: [
    { kind: "folder", label: "Game folder", path: "D:\\Games\\Hades", bytes: 5242880, note: "" },
    { kind: "collections", label: "Collections", path: null, bytes: 0, note: "Roguelikes" },
  ],
  leftovers: [
    { label: "Saved Games", path: "C:\\Users\\me\\Saved Games\\Hades", bytes: 2048, save: true },
    { label: "Start menu", path: "C:\\Start\\Hades.lnk", bytes: 1024, save: false },
  ],
};

test("every removed item shows its size and where it lives", () => {
  assert.deepEqual(itemRows(plan), [
    { label: "Game folder", size: "5.0 MB", where: "D:\\Games\\Hades" },
    { label: "Collections", size: "", where: "Roguelikes" },
  ]);
});

test("leftovers are optional rows with saves marked", () => {
  const rows = leftoverRows(plan);
  assert.deepEqual(rows.map((row) => [row.label, row.size, row.warning]), [["Saved Games", "2 KB", "Saves"], ["Start menu", "1 KB", ""]]);
});

test("the total grows only with ticked leftovers and warns about saves", () => {
  assert.equal(total(plan, []), 5242880);
  assert.equal(total(plan, ["C:\\Start\\Hades.lnk"]), 5243904);
  assert.equal(confirmText(plan, [], false), "5.0 MB will be freed. The game folder is moved to the Recycle Bin.");
  assert.match(confirmText(plan, ["C:\\Users\\me\\Saved Games\\Hades"], true), /deleted permanently\. 1 save folder\(s\) will be removed too\.$/);
});
