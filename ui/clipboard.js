import { toast } from "./activity.js";

/** @param {string} text */
function legacyCopy(text) {
  const previous = document.activeElement;
  const field = document.createElement("textarea");
  field.className = "copy-buffer";
  field.readOnly = true;
  field.value = text;
  document.body.append(field);
  try {
    field.focus({ preventScroll: true });
    field.select();
    return document.execCommand("copy");
  } catch {
    return false;
  } finally {
    field.remove();
    if (previous instanceof HTMLElement) previous.focus({ preventScroll: true });
  }
}

/** @param {string} text */
function manualCopy(text) {
  const dialog = document.createElement("dialog");
  dialog.className = "copy-manual";
  dialog.setAttribute("aria-label", "Copy path");
  const hint = document.createElement("label");
  hint.textContent = /Macintosh/.test(navigator.userAgent)
    ? "Clipboard unavailable. Press ⌘ C to copy the selected path."
    : "Clipboard unavailable. Press Ctrl+C to copy the selected path.";
  const path = document.createElement("textarea");
  path.readOnly = true;
  path.value = text;
  hint.append(path);
  const close = document.createElement("button");
  close.type = "button";
  close.textContent = "Close";
  close.onclick = () => dialog.close();
  dialog.append(hint, close);
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
  path.focus();
  path.select();
}

/** @param {{ target?: string, folder?: string }} game */
export async function copyPath(game) {
  const path = game.target || game.folder;
  if (!path) return toast("There is no path to copy.", "bad");
  try {
    await navigator.clipboard.writeText(path);
  } catch {
    if (!legacyCopy(path)) return manualCopy(path);
  }
  toast("Path copied.", "good");
}
