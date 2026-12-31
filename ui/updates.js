import { toast } from "./activity.js";
import { invoke } from "./common.js";
import { dueForCheck, progressText } from "./updates-model.js";

const CHECKED = "fit.updateChecked";
/** @type {string | null} */
let downloading = null;

// One toast for the whole update: quiet progress, then Restart to update.
/** @param {string} version */
function updateToast(version) {
  const content = document.createElement("div");
  content.dataset.tone = "neutral";
  content.dataset.life = String(60 * 60 * 1000);
  const label = document.createElement("span");
  label.className = "toast-text";
  label.textContent = "Downloading update…";
  label.title = "Fit " + version + " downloads in the background";
  label.setAttribute("aria-live", "off");
  const button = document.createElement("button");
  button.type = "button";
  button.className = "toast-undo";
  button.textContent = "Restart to update";
  button.hidden = true;
  content.append(label, button);
  toast(content, "neutral", "update|" + version);
  return { label, button };
}

/** @param {unknown} error */
function failed(error) {
  document.querySelectorAll('#toasts [data-key^="update|"]').forEach((item) => item.remove());
  toast("The update did not install, Fit keeps running this version: " + error, "bad");
}

/** @param {string} version */
async function prepare(version) {
  const { label, button } = updateToast(version);
  /** @type {{ onmessage: (message: import("./bindings").UpdateProgress) => void }} */
  const progress = new window.__TAURI__.core.Channel();
  progress.onmessage = ({ done, total }) => { label.textContent = progressText(done, total); };
  try {
    await invoke("update_download", { progress });
  } catch (error) {
    downloading = null;
    return failed(error);
  }
  label.textContent = "Update ready";
  label.title = "Fit " + version + " is downloaded and verified";
  button.hidden = false;
  button.onclick = async () => {
    button.disabled = true;
    button.textContent = "Restarting…";
    window.dispatchEvent(new Event("fit:before-update"));
    try {
      await invoke("update_install");
    } catch (error) {
      downloading = null;
      failed(error);
    }
  };
}

export async function checkForUpdates({ quiet = false } = {}) {
  try {
    const found = await invoke("update_check");
    localStorage.setItem(CHECKED, String(Date.now()));
    if (found && downloading !== found.version) {
      downloading = found.version;
      prepare(found.version);
    } else if (!found && !quiet) toast("Fit is up to date.", "good");
    return found;
  } catch (error) {
    if (!quiet) toast("Could not check for updates: " + error, "warn");
    return null;
  }
}

export function checkOnStart() {
  if (/Windows/.test(navigator.userAgent) && dueForCheck(localStorage.getItem(CHECKED))) setTimeout(() => checkForUpdates({ quiet: true }), 5000);
}
