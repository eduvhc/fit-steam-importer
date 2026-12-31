import { invoke, byId, gameKey, confirmAction } from "./common.js";
import { toast } from "./activity.js";
import { settings, updateSettings } from "./settings.js";
import { store, startJob, waitIdle } from "./live.js";
import { hasFiles, findDropped, dropPlan } from "./drop-model.js";

const overlay = byId("drop-overlay");
let depth = 0;

/** @typedef {import("./bindings").Dropped} Dropped */

/** @param {boolean} visible */
function show(visible) {
  overlay.hidden = !visible;
  document.body.classList.toggle("dropping", visible);
}

/** @param {string | undefined} name @param {boolean | undefined} isDir @returns {Promise<Dropped | null>} */
async function locate(name, isDir) {
  const root = settings().gamesFolder || "your games folder";
  const outside = await confirmAction(
    "Add a game from another folder?",
    name + " is not in your games folder (" + root + "). Pick it, and Fit will look in that folder for games from now on.",
    isDir ? "Pick the folder" : "Pick the executable",
  );
  if (!outside) return null;
  const options = isDir
    ? { directory: true, multiple: false, title: "Where is " + name + "?" }
    : { directory: false, multiple: false, title: "Where is " + name + "?", filters: /Windows/.test(navigator.userAgent) ? [{ name: "Game", extensions: ["exe"] }] : [] };
  const path = await invoke("plugin:dialog|open", { options });
  return typeof path === "string" ? invoke("library_inspect_drop", { path }) : null;
}

/** @param {Dropped} info */
async function confirmOutside(info) {
  const root = settings().gamesFolder || "your games folder";
  return confirmAction(
    "Add a game from another folder?",
    info.folder + " is not in your games folder (" + root + "). Fit will look in that folder for games from now on.",
    "Add to library",
  );
}

/**
 * Adds a dropped folder or exe: finds its game, asks before outside folders, scans and adds it.
 * @param {{ name?: string, isDir?: boolean, path?: string }} dropped
 */
export async function addDropped({ name, isDir, path }) {
  /** @type {Dropped | null} */
  let info = /** @type {Dropped} */ (await invoke("library_inspect_drop", path ? { path } : { name }));
  let plan = dropPlan(info, findDropped(store.get().games, /** @type {Dropped} */ (info)));
  if (plan.action === "locate") {
    info = await locate(name, isDir);
    if (!info) return;
    plan = dropPlan(info, findDropped(store.get().games, info));
  } else if (plan.action === "confirm-outside" && info && !(await confirmOutside(info))) return;
  if (!info) return;
  if (plan.action === "reject") return toast(plan.message ?? "", "warn");
  if (!info.inside) {
    const extra = settings().extraGameFolders || [];
    if (!extra.includes(info.folder)) await updateSettings({ extraGameFolders: [...extra, info.folder] });
    plan = dropPlan(info, findDropped(store.get().games, info));
  }
  if (plan.action === "confirm-outside" || plan.action === "scan") {
    toast("Looking at " + (name || info.folder) + "…");
    await startJob("scan");
    await waitIdle();
    plan = dropPlan({ ...info, inside: true }, findDropped(store.get().games, info));
    if (plan.action === "scan") return toast("No game was found in " + info.folder + ".", "warn");
  }
  const game = findDropped(store.get().games, info);
  const { openGame } = await import("./library.js");
  if (game) openGame(gameKey(game));
  if (plan.action === "open" || plan.action === "choose") return toast(plan.message ?? "", plan.action === "choose" ? "warn" : "neutral");
  if (plan.action === "add") {
    const { runBulk } = await import("./game-menu.js");
    if (game) await runBulk(true, plan.target, [game]);
  }
}

document.addEventListener("dragenter", (event) => {
  if (!hasFiles(event.dataTransfer?.types)) return;
  event.preventDefault();
  depth += 1;
  show(true);
});
document.addEventListener("dragover", (event) => {
  if (!hasFiles(event.dataTransfer?.types)) return;
  event.preventDefault();
  /** @type {DataTransfer} */ (event.dataTransfer).dropEffect = "copy";
});
document.addEventListener("dragleave", (event) => {
  if (!hasFiles(event.dataTransfer?.types)) return;
  depth = Math.max(0, depth - 1);
  if (!depth) show(false);
});
document.addEventListener("drop", async (event) => {
  if (!hasFiles(event.dataTransfer?.types)) return;
  event.preventDefault();
  depth = 0;
  show(false);
  const items = [.../** @type {DataTransfer} */ (event.dataTransfer).items].map((item) => item.webkitGetAsEntry?.()).filter((entry) => entry != null);
  for (const entry of items) {
    try {
      await addDropped({ name: entry.name, isDir: entry.isDirectory });
    } catch (error) {
      toast(String(error), "bad");
    }
  }
});
