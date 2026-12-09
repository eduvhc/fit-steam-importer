// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
const norm = (path) => String(path || "").replace(/\//g, "\\").replace(/[\\/]+$/, "").toLowerCase();

export const hasFiles = (types) => [...(types || [])].includes("Files");

export function findDropped(games, info) {
  const folder = norm(info.folder);
  const exe = norm(info.exe);
  return games.find((game) => (exe && norm(game.target) === exe) || norm(game.folder) === folder) || null;
}

export function dropPlan(info, game) {
  if (!info || info.kind === "other") return { action: "reject", message: "Drop a game folder or its .exe to add it." };
  if (info.kind === "missing") return { action: "locate" };
  if (!info.inside) return { action: "confirm-outside" };
  if (!game) return { action: "scan" };
  const onPc = game.app_id != null || game.shortcut_id != null;
  if (onPc && game.vibepollo) return { action: "open", message: game.name + " is already on your PC and streams to TV & Deck." };
  if (!game.target && game.app_id == null) return { action: "choose", message: "Choose which .exe starts " + game.name + "." };
  return { action: "add", target: onPc ? "vibepollo" : game.vibepollo ? "steam" : "both" };
}
