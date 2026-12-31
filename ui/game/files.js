import { runManaged } from "../game-menu.js";
import { copyPath } from "../clipboard.js";
import { toast } from "../activity.js";
import { byId } from "../common.js";

/** @param {import("../bindings").Game | null} game */
export function renderLocation(game) {
  const cell = byId("hero-detail");
  const path = game?.target || game?.folder || "";
  if (!path || !game) return cell.replaceChildren("–");
  const text = document.createElement("code");
  text.className = "location-path";
  text.textContent = path;
  text.title = path;
  const copy = document.createElement("button");
  copy.type = "button";
  copy.className = "link-button";
  copy.textContent = "Copy";
  copy.onclick = () => copyPath(game);
  const open = document.createElement("button");
  open.type = "button";
  open.className = "link-button";
  open.textContent = "Open folder";
  open.onclick = () => runManaged("explorer", game).catch((/** @type {unknown} */ error) => toast(String(error), "bad"));
  cell.replaceChildren(text, copy, open);
}
