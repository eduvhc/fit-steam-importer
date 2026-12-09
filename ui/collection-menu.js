// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { collectionsView, toggleSync, deleteCollection } from "./collections.js";

const menu = document.getElementById("collection-menu");
let open = null;

export function closeCollectionMenu(restore = false) {
  if (menu.hidden) return;
  menu.hidden = true;
  if (restore && open?.anchor?.isConnected) open.anchor.focus();
  open = null;
}

export function openCollectionMenu(id, event, anchor, onRename) {
  event?.preventDefault();
  event?.stopPropagation();
  const collection = collectionsView().collections.find((item) => item.id === id);
  if (!collection) return;
  open = { id, anchor, onRename };
  menu.querySelector('[data-action="syncPc"]').setAttribute("aria-checked", String(!!collection.syncPc));
  menu.querySelector('[data-action="syncDeck"]').setAttribute("aria-checked", String(!!collection.syncDeck));
  menu.setAttribute("aria-label", collection.name);
  menu.hidden = false;
  const rect = anchor.getBoundingClientRect();
  const x = event?.clientX || rect.left + 12;
  const y = rect.bottom + 2;
  menu.style.left = Math.max(4, Math.min(x, innerWidth - menu.offsetWidth - 4)) + "px";
  menu.style.top = Math.max(4, Math.min(y, innerHeight - menu.offsetHeight - 4)) + "px";
  menu.querySelector("button").focus();
}

menu.addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (!button || !open) return;
  const { id, onRename } = open;
  closeCollectionMenu(button.dataset.action !== "rename");
  if (button.dataset.action === "rename") return onRename?.();
  if (button.dataset.action === "delete") return deleteCollection(id);
  return toggleSync(id, button.dataset.action);
});
menu.addEventListener("keydown", (event) => {
  const items = [...menu.querySelectorAll("button")];
  const index = items.indexOf(document.activeElement);
  const go = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: items.length - 1 }[event.key];
  if (event.key === "Escape" || event.key === "Tab") {
    event.preventDefault();
    return closeCollectionMenu(true);
  }
  if (go === undefined) return;
  event.preventDefault();
  items[(go + items.length) % items.length].focus();
});
document.addEventListener("pointerdown", (event) => {
  if (!menu.contains(event.target)) closeCollectionMenu();
});
window.addEventListener("blur", () => closeCollectionMenu());
window.addEventListener("resize", () => closeCollectionMenu());
