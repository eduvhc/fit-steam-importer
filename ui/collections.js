// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { toast, undoToast } from "./activity.js";
import { invoke } from "./common.js";
import * as model from "./collections-model.js";

const listeners = new Set();
/** @type {import("./bindings").CollectionsView} */
let view = { collections: [] };
let loading;

export const collectionsView = () => view;
export const onCollections = (listener) => listeners.add(listener);
const notify = () => listeners.forEach((listener) => listener(view));

export function loadCollections(fetch = false) {
  if (loading && !fetch) return loading;
  loading = invoke("collections_view", { fetch })
    .then((next) => {
      view = next;
      notify();
    })
    .catch((error) => toast(String(error), "bad"))
    .finally(() => (loading = null));
  return loading;
}

async function save(list) {
  try {
    view = await invoke("collections_save", { list: list.map(model.plain) });
    notify();
    return true;
  } catch (error) {
    toast(String(error), "bad");
    return false;
  }
}

const current = () => view.collections.map(model.plain);
const find = (id) => view.collections.find((item) => item.id === id);
const count = (n) => n + (n === 1 ? " game" : " games");

async function saveWithUndo(list, text) {
  const before = current();
  if (await save(list)) undoToast(text, () => save(before));
}

export function addTo(id, keys) {
  const { list, added } = model.addKeys(current(), id, keys);
  if (!added.length) return toast("Already in " + (find(id)?.name || "the collection") + ".");
  return saveWithUndo(list, "Added " + count(added.length) + " to " + find(id).name);
}

export function removeFrom(id, keys) {
  const { list, removed } = model.removeKeys(current(), id, keys);
  if (!removed.length) return;
  return saveWithUndo(list, "Removed " + count(removed.length) + " from " + find(id).name);
}

export function toggleIn(id, keys, checked) {
  return checked === "true" ? removeFrom(id, keys) : addTo(id, keys);
}

export function reorderIn(id, keys, before) {
  const list = model.reorderKeys(current(), id, keys, before);
  if (list !== current() && JSON.stringify(list) !== JSON.stringify(current())) return save(list);
}

export function moveCollection(id, before) {
  return save(model.moveCollection(current(), id, before));
}

export async function createCollection(name, keys = []) {
  const { list, error } = model.createCollection(current(), name, keys);
  if (error) return toast(error, "warn"), false;
  const done = await save(list);
  if (done) toast("Created " + model.cleanName(name) + (keys.length ? " with " + count(keys.length) : "") + ".");
  return done;
}

export async function renameCollection(id, name) {
  const { list, error } = model.renameCollection(current(), id, name);
  if (error) return toast(error, "warn"), false;
  return save(list);
}

export const toggleSync = (id, field) => save(model.toggleSync(current(), id, field));

export function deleteCollection(id) {
  const name = find(id)?.name || "collection";
  return saveWithUndo(model.deleteCollection(current(), id), "Deleted " + name);
}

export async function syncCollectionsToPc() {
  try {
    toast(await invoke("collections_sync_pc"));
  } catch (error) {
    toast(String(error), "bad");
  }
}

function element(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

let dragged = null;
export const dragging = () => dragged;

export function makeDraggable(node, keys, source) {
  node.draggable = true;
  node.addEventListener("dragstart", (event) => {
    const list = keys();
    dragged = { keys: list, source: typeof source === "function" ? source() : source };
    event.dataTransfer.effectAllowed = "copyMove";
    event.dataTransfer.setData("text/plain", list.join("\n"));
    const badge = element("div", { className: "drag-badge", textContent: list.length === 1 ? "1 game" : list.length + " games" });
    document.body.append(badge);
    event.dataTransfer.setDragImage(badge, -8, -8);
    setTimeout(() => badge.remove());
    document.body.classList.add("dragging-games");
  });
  node.addEventListener("dragend", () => {
    dragged = null;
    document.body.classList.remove("dragging-games");
    document.querySelectorAll(".drop-target").forEach((item) => item.classList.remove("drop-target"));
  });
}

export function makeDropTarget(node, id) {
  node.dataset.dropCollection = id;
  node.addEventListener("dragover", (event) => {
    if (!dragged || dragged.source === id) return;
    event.preventDefault();
    event.stopPropagation();
    event.dataTransfer.dropEffect = "copy";
    node.classList.add("drop-target");
  });
  node.addEventListener("dragleave", (event) => {
    if (!node.contains(event.relatedTarget)) node.classList.remove("drop-target");
  });
  node.addEventListener("drop", (event) => {
    if (!dragged) return;
    event.preventDefault();
    event.stopPropagation();
    node.classList.remove("drop-target");
    addTo(id, dragged.keys);
    dragged = null;
  });
}

document.addEventListener("dragover", (event) => {
  if (!dragged?.source || event.target.closest?.(`[data-collection="${dragged.source}"]`)) return;
  event.preventDefault();
  event.dataTransfer.dropEffect = "move";
});
document.addEventListener("drop", (event) => {
  if (!dragged?.source || event.target.closest?.(`[data-collection="${dragged.source}"]`)) return;
  event.preventDefault();
  removeFrom(dragged.source, dragged.keys);
  dragged = null;
});
