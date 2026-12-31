import { tauri } from "./setup.js";
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as model from "../ui/collections-model.js";

const list = [
  { id: "fit-c-a", name: "Favourites", games: ["app:1", "app:2", "app:3"], syncPc: false, syncDeck: false },
  { id: "fit-c-b", name: "Tactical & Mil-sim", games: ["app:4"], syncPc: true, syncDeck: true },
  { id: "fit-c-c", name: "Later", games: [], syncPc: false, syncDeck: false },
];

test("dropping games adds only the new ones and keeps the others untouched", () => {
  const { list: next, added } = model.addKeys(list, "fit-c-c", ["app:9", "app:9", "app:1"]);
  assert.deepEqual(added, ["app:9", "app:1"]);
  assert.deepEqual(next.find((item) => item.id === "fit-c-c").games, ["app:9", "app:1"]);
  assert.equal(next[0], list[0]);
  assert.deepEqual(model.addKeys(list, "fit-c-a", ["app:1"]).added, []);
  assert.deepEqual(model.addKeys(list, "missing", ["app:1"]).added, []);
});

test("dragging out or Remove from collection takes games out", () => {
  const { list: next, removed } = model.removeKeys(list, "fit-c-a", ["app:2", "app:7"]);
  assert.deepEqual(removed, ["app:2"]);
  assert.deepEqual(next[0].games, ["app:1", "app:3"]);
  assert.deepEqual(list[0].games, ["app:1", "app:2", "app:3"]);
});

test("dragging covers inside a collection reorders them", () => {
  assert.deepEqual(model.reorderKeys(list, "fit-c-a", ["app:3"], "app:1")[0].games, ["app:3", "app:1", "app:2"]);
  assert.deepEqual(model.reorderKeys(list, "fit-c-a", ["app:1", "app:2"], null)[0].games, ["app:3", "app:1", "app:2"]);
  assert.deepEqual(model.reorderKeys(list, "fit-c-a", ["app:1", "app:3"], "app:2")[0].games, ["app:1", "app:3", "app:2"]);
  assert.equal(model.reorderKeys(list, "fit-c-a", ["app:1"], "app:2"), list);
  assert.equal(model.reorderKeys(list, "fit-c-a", ["app:1"], "app:1"), list);
  const games = [{ k: "app:2" }, { k: "app:1" }, { k: "app:3" }];
  assert.deepEqual(model.orderedIn(games, list[0], (game) => game.k).map((game) => game.k), ["app:1", "app:2", "app:3"]);
});

test("new and renamed collections need a unique name", () => {
  assert.equal(model.createCollection(list, "  ").error, "Give the collection a name.");
  assert.match(model.createCollection(list, "later").error, /already/);
  const made = model.createCollection(list, " Co-op night ", ["app:1", "app:1"]);
  assert.equal(made.error, null);
  assert.deepEqual(made.list.at(-1), { id: "", name: "Co-op night", games: ["app:1"], syncPc: false, syncDeck: false });
  assert.match(model.renameCollection(list, "fit-c-a", "Later").error, /already/);
  assert.equal(model.renameCollection(list, "fit-c-a", "favourites").list[0].name, "favourites");
});

test("the right-click checklist shows in, out and partly in", () => {
  assert.deepEqual(
    model.checklist(list, ["app:1", "app:4"]).map((item) => item.checked),
    ["mixed", "mixed", "false"],
  );
  assert.deepEqual(model.checklist(list, ["app:1"]).map((item) => item.checked), ["true", "false", "false"]);
});

test("Delete collection is a labelled red text item with readable contrast", () => {
  const html = readFileSync(new URL("../ui/index.html", import.meta.url), "utf8");
  const css = readFileSync(new URL("../ui/style.css", import.meta.url), "utf8");
  assert.match(html, /<button role="menuitem" data-action="delete" class="group-start delete-collection">Delete collection<\/button>/);
  assert.equal(model.DELETE_LABEL, "Delete collection");
  const theme = readFileSync(new URL("../ui/shell/theme.css", import.meta.url), "utf8");
  assert.match(css, /#collection-menu \.delete-collection \{ color: var\(--bad\)/);
  for (const [, colors] of theme.matchAll(/:root(?:\[data-theme="light"\])?\s*\{([^}]*)\}/g)) {
    const menu = colors.match(/--panel: (#[0-9a-f]{6})/)[1];
    const red = colors.match(/--bad: (#[0-9a-f]{6})/)[1];
    assert.ok(model.contrast(red, menu) >= 4.5, "contrast " + model.contrast(red, menu));
  }
  const hover = css.match(/#collection-menu \.delete-collection:is\(:hover, :focus-visible\) \{ background: (#[0-9a-f]{6}); color: (#[0-9a-f]{6})/);
  assert.ok(model.contrast(hover[2], hover[1]) >= 4.5);
  assert.doesNotMatch(html, /collection-dialog|data-collection-kind|chip-builder|Dynamic/);
});

const view = { collections: list.map((item) => ({ ...item, members: item.games })) };
tauri.handle("collections_view", view);
tauri.handle("collections_save", ({ list: saved }) => ({ collections: saved.map((item) => ({ ...item, members: item.games })) }));
const collections = await import("../ui/collections.js");
await collections.loadCollections();
const saves = () => tauri.calls("collections_save");
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

test("adds and deletes save the plain list without members", async () => {
  const start = saves().length;
  await collections.addTo("fit-c-c", ["app:5"]);
  await settle();
  assert.ok(saves().at(-1).list.every((item) => !("members" in item)));
  assert.deepEqual(saves().at(-1).list.find((item) => item.id === "fit-c-c").games, ["app:5"]);
  await collections.deleteCollection("fit-c-b");
  await settle();
  assert.equal(saves().at(-1).list.some((item) => item.id === "fit-c-b"), false);
  assert.equal(saves().length, start + 2);
});

test("Undo after add, remove and delete saves the list as it was before", async () => {
  const made = [];
  const create = document.createElement;
  document.createElement = (tag) => {
    const item = create(tag);
    made.push(item);
    return item;
  };
  const undoLast = async () => {
    const button = made.filter((item) => item.className === "toast-undo").at(-1);
    await button.onclick();
    await settle();
  };
  try {
    const before = JSON.stringify(saves().at(-1).list);
    await collections.addTo("fit-c-a", ["app:8", "app:9"]);
    await settle();
    assert.deepEqual(saves().at(-1).list.find((item) => item.id === "fit-c-a").games, ["app:1", "app:2", "app:3", "app:8", "app:9"]);
    await undoLast();
    assert.equal(JSON.stringify(saves().at(-1).list), before);
    await collections.removeFrom("fit-c-a", ["app:2"]);
    await settle();
    await undoLast();
    assert.deepEqual(saves().at(-1).list.find((item) => item.id === "fit-c-a").games, ["app:1", "app:2", "app:3"]);
    await collections.deleteCollection("fit-c-a");
    await settle();
    await undoLast();
    assert.equal(JSON.stringify(saves().at(-1).list), before);
  } finally {
    document.createElement = create;
  }
});
