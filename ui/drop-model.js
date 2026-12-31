/** @typedef {import("./bindings").Game} Game */
/** @typedef {import("./bindings").Dropped} Dropped */

/** @param {string | null | undefined} path */
const norm = (path) => path?.startsWith("/") ? path.replace(/\/+$/, "") : String(path || "").replace(/\//g, "\\").replace(/[\\/]+$/, "").toLowerCase();

/** @param {Iterable<string> | null | undefined} types */
export const hasFiles = (types) => [...(types || [])].includes("Files");

/** @param {Game[]} games @param {Dropped} info */
export function findDropped(games, info) {
  const folder = norm(info.folder);
  const exe = norm(info.exe);
  return games.find((game) => (exe && norm(game.target) === exe) || norm(game.folder) === folder) || null;
}

/**
 * What to do with a dropped folder or exe.
 * @param {Dropped | null} info @param {Game | null} game
 * @returns {{ action: string, message?: string, target?: "steam" | "vibepollo" | "both" }}
 */
export function dropPlan(info, game) {
  if (!info || info.kind === "other") return { action: "reject", message: "Drop a game folder or its executable to add it." };
  if (info.kind === "missing") return { action: "locate" };
  if (!info.inside) return { action: "confirm-outside" };
  if (!game) return { action: "scan" };
  const onPc = game.app_id != null || game.shortcut_id != null;
  if (onPc && game.vibepollo) return { action: "open", message: game.name + " is already on your PC and streams to TV & Deck." };
  if (!game.target && game.app_id == null) return { action: "choose", message: "Choose which executable starts " + game.name + "." };
  return { action: "add", target: onPc ? "vibepollo" : game.vibepollo ? "steam" : "both" };
}
