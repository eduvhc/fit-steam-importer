import { invoke, byId, gameKey } from "./common.js";
import { toast } from "./activity.js";
import { settings } from "./settings.js";
import { itemRows, leftoverRows, confirmText } from "./uninstall-model.js";

const dialog = byId("uninstall-dialog");
/** @type {{ game: import("./bindings").Game, plan: import("./bindings").Plan } | null} */
let current = null;

const chosen = () => [...dialog.querySelectorAll("input[data-path]:checked")].map((box) => box.dataset.path);

/** @param {string} text @param {string} className */
function cell(text, className) {
  const span = document.createElement("span");
  span.className = className;
  span.textContent = text;
  return span;
}

function refresh() {
  if (!current) return;
  byId("uninstall-summary").textContent = confirmText(current.plan, chosen(), !!settings().uninstallPermanent);
}

/** @param {import("./bindings").Plan} plan */
function render(plan) {
  byId("uninstall-heading").textContent = "Uninstall " + plan.game;
  byId("uninstall-items").replaceChildren(
    ...itemRows(plan).map((row) => {
      const item = document.createElement("li");
      item.append(cell(row.label, "uninstall-label"), cell(row.size, "uninstall-size"), cell(row.where, "uninstall-where"));
      return item;
    }),
  );
  const leftovers = leftoverRows(plan);
  byId("uninstall-leftovers-section").hidden = !leftovers.length;
  byId("uninstall-leftovers").replaceChildren(
    ...leftovers.map((row) => {
      const item = document.createElement("li");
      const label = document.createElement("label");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.dataset.path = row.path ?? "";
      box.onchange = refresh;
      label.append(box, cell(row.label, "uninstall-label"), cell(row.size, "uninstall-size"), cell(row.path ?? "", "uninstall-where"));
      if (row.save) label.append(cell(row.warning, "uninstall-save"));
      item.append(label);
      return item;
    }),
  );
  refresh();
}

/** @param {import("./bindings").Game} game */
export async function openUninstall(game) {
  try {
    const plan = await invoke("uninstall_preview", { key: gameKey(game) });
    current = { game, plan };
    render(plan);
    if (!dialog.open) dialog.showModal();
  } catch (error) {
    toast(String(error), "bad");
  }
}

byId("uninstall-cancel").onclick = () => dialog.close();
byId("uninstall-confirm").onclick = async () => {
  if (!current) return;
  const leftovers = chosen();
  dialog.close();
  try {
    await invoke("uninstall_game", { key: gameKey(current.game), leftovers });
  } catch (error) {
    toast(String(error), "bad");
  }
};
