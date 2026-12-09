// Drag and drop: games into collections and within one, and reordering collections.
import { moveCollection, makeDraggable, makeDropTarget, dragging, reorderIn } from "../collections.js";
import { selection, key, userScope } from "./state.js";

/** A game tile: drag it (with the selection) to a collection, or drop games before it to reorder. */
/** @param {HTMLElement} button @param {import("../bindings").Game} game */
export function wireTileDrag(button, game) {
  makeDraggable(button, () => (selection.has(key(game)) ? [...selection] : [key(game)]), userScope);
  button.addEventListener("dragover", (/** @type {DragEvent} */ event) => {
    const moving = dragging();
    if (!moving || !userScope() || moving.source !== userScope() || moving.keys.includes(key(game))) return;
    event.preventDefault();
    event.stopPropagation();
    /** @type {DataTransfer} */ (event.dataTransfer).dropEffect = "move";
    button.classList.add("drop-before");
  });
  button.addEventListener("dragleave", () => button.classList.remove("drop-before"));
  button.addEventListener("drop", (/** @type {DragEvent} */ event) => {
    const moving = dragging();
    button.classList.remove("drop-before");
    if (!moving || !userScope() || moving.source !== userScope()) return;
    event.preventDefault();
    event.stopPropagation();
    reorderIn(userScope(), moving.keys, key(game));
  });
}

/** A collection row: drag it to reorder collections, or drop games on it to add them. */
/** @param {HTMLElement} button @param {string} id */
export function wireCollectionDrag(button, id) {
  button.draggable = true;
  button.addEventListener("dragstart", (/** @type {DragEvent} */ event) => {
    if (event.target !== button) return;
    /** @type {DataTransfer} */ (event.dataTransfer).setData("application/x-fit-collection", id);
    /** @type {DataTransfer} */ (event.dataTransfer).effectAllowed = "move";
  });
  button.addEventListener("dragover", (/** @type {DragEvent} */ event) => {
    if (!/** @type {DataTransfer} */ (event.dataTransfer).types.includes("application/x-fit-collection")) return;
    event.preventDefault();
    button.classList.add("drop-before");
  });
  button.addEventListener("dragleave", () => button.classList.remove("drop-before"));
  button.addEventListener("drop", (/** @type {DragEvent} */ event) => {
    const moved = /** @type {DataTransfer} */ (event.dataTransfer).getData("application/x-fit-collection");
    button.classList.remove("drop-before");
    if (!moved) return;
    event.preventDefault();
    event.stopPropagation();
    moveCollection(moved, id);
  });
  makeDropTarget(button, id);
}
