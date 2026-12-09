// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { bytes } from "./deck-run-model.js";

export const sizeText = (count) => (count > 0 ? bytes(count) : "");

export function itemRows(plan) {
  return plan.items.map((item) => ({ label: item.label, size: sizeText(item.bytes), where: item.path || item.note || "" }));
}

export function leftoverRows(plan) {
  return plan.leftovers.map((item) => ({ path: item.path, label: item.label, size: sizeText(item.bytes), save: item.save, warning: item.save ? "Saves" : "" }));
}

export function total(plan, chosen) {
  const extra = plan.leftovers.filter((item) => chosen.includes(item.path)).reduce((sum, item) => sum + item.bytes, 0);
  return plan.total + extra;
}

export function confirmText(plan, chosen, permanent) {
  const saves = plan.leftovers.filter((item) => item.save && chosen.includes(item.path)).length;
  const where = permanent ? "deleted permanently" : "moved to the Recycle Bin";
  return `${bytes(total(plan, chosen))} will be freed. The game folder is ${where}.` + (saves ? ` ${saves} save folder(s) will be removed too.` : "");
}
