import { bytes } from "./deck-run-model.js";

/** @typedef {import("./bindings").Plan} Plan */

/** @param {number} count */
export const sizeText = (count) => (count > 0 ? bytes(count) : "");

/** @param {Plan} plan */
export function itemRows(plan) {
  return plan.items.map((item) => ({ label: item.label, size: sizeText(item.bytes), where: item.path || item.note || "" }));
}

/** @param {Plan} plan */
export function leftoverRows(plan) {
  return plan.leftovers.map((item) => ({ path: item.path, label: item.label, size: sizeText(item.bytes), save: item.save, warning: item.save ? "Saves" : "" }));
}

/** @param {Plan} plan @param {(string | null | undefined)[]} chosen */
export function total(plan, chosen) {
  const extra = plan.leftovers.filter((item) => chosen.includes(item.path)).reduce((sum, item) => sum + item.bytes, 0);
  return plan.total + extra;
}

/** @param {Plan} plan @param {(string | null | undefined)[]} chosen @param {boolean} permanent */
export function confirmText(plan, chosen, permanent) {
  const saves = plan.leftovers.filter((item) => item.save && chosen.includes(item.path)).length;
  const where = permanent ? "deleted permanently" : "moved to the Recycle Bin";
  return `${bytes(total(plan, chosen))} will be freed. The game folder is ${where}.` + (saves ? ` ${saves} save folder(s) will be removed too.` : "");
}
