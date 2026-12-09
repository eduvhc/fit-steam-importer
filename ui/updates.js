import { toast } from "./activity.js";
import { dueForCheck } from "./updates-model.js";

const invoke = (...args) => window.__TAURI__.core.invoke(...args);
const CHECKED = "fit.updateChecked";

function offer(version) {
  const content = document.createElement("div");
  content.dataset.tone = "neutral";
  content.dataset.life = String(60 * 60 * 1000);
  const label = document.createElement("span");
  label.className = "toast-text";
  label.textContent = "Update available";
  label.title = "Fit " + version + " is available";
  const button = document.createElement("button");
  button.type = "button";
  button.className = "toast-undo";
  button.textContent = "Restart to update";
  button.onclick = async () => {
    button.disabled = true;
    button.textContent = "Updating…";
    try {
      await invoke("update_install");
    } catch (error) {
      button.closest(".toast")?.remove();
      toast(String(error), "bad");
    }
  };
  content.append(label, button);
  toast(content, "neutral", "update|" + version);
}

export async function checkForUpdates({ quiet = false } = {}) {
  try {
    const found = await invoke("update_check");
    localStorage.setItem(CHECKED, String(Date.now()));
    if (found) offer(found.version);
    else if (!quiet) toast("Fit is up to date.", "good");
    return found;
  } catch (error) {
    if (!quiet) toast("Could not check for updates: " + error, "warn");
    return null;
  }
}

export function checkOnStart() {
  if (dueForCheck(localStorage.getItem(CHECKED))) setTimeout(() => checkForUpdates({ quiet: true }), 5000);
}
