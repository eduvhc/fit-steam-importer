export const SETUP_STEPS = ["steam", "vibepollo", "sgdb", "deck", "folder"];

/** @typedef {{ id: string, label: string, ok: boolean, status: string, optional?: boolean, off?: boolean, fix?: string }} Row */

/**
 * The setup checklist rows.
 * @param {{ integrations?: Partial<import("./bindings").Integrations>, settings?: import("./bindings").Settings, deckOnline?: boolean | null, folderKind?: string | null, games?: number }} [state]
 * @returns {Row[]}
 */
export function checklist({ integrations = {}, settings = {}, deckOnline = null, folderKind = null, games = 0 } = {}) {
  const steam = integrations.steam;
  /** @type {Row[]} */
  const rows = [
    steam
      ? { id: "steam", label: "Steam found", ok: true, status: steam.account ? "Signed in as " + steam.account : "Installed" }
      : { id: "steam", label: "Steam found", ok: false, status: integrations.steamError || "Steam was not found on this PC", fix: "Check again" },
    integrations.vibepolloUser
      ? { id: "vibepollo", label: "Vibepollo signed in", ok: true, status: "Signed in as " + integrations.vibepolloUser }
      : { id: "vibepollo", label: "Vibepollo signed in", ok: false, status: "Needed to stream games to your TV and Deck", fix: "Sign in" },
    integrations.sgdbKey
      ? { id: "sgdb", label: "SteamGridDB key", ok: true, status: "Saved · extra covers and artwork" }
      : { id: "sgdb", label: "SteamGridDB key", ok: false, optional: true, off: true, status: "Optional · more covers to choose from", fix: "Add key" },
  ];
  if (!settings.deckEnabled) rows.push({ id: "deck", label: "Deck connected", ok: false, optional: true, off: true, status: "Off · turn it on to put games on the Deck", fix: "Set up" });
  else if (deckOnline === true) rows.push({ id: "deck", label: "Deck connected", ok: true, status: "Online at " + settings.deckHost });
  else rows.push({ id: "deck", label: "Deck connected", ok: false, optional: true, status: deckOnline === false ? "Not reachable at " + settings.deckHost + " · wake it or check the address" : "Checking " + (settings.deckHost || "the Deck") + "…", fix: "Test" });
  rows.push(
    folderKind === "dir"
      ? { id: "folder", label: "Games folder", ok: true, status: settings.gamesFolder + (games ? " · " + games + (games === 1 ? " game" : " games") : "") }
      : { id: "folder", label: "Games folder", ok: false, status: settings.gamesFolder ? settings.gamesFolder + " does not exist" : "Choose where your games are installed", fix: "Choose" },
  );
  return rows;
}

/** @type {Record<string, { title: string, icon: string, page: string }>} */
export const OVERVIEW = {
  steam: { title: "PC Steam", icon: "steam", page: "advanced" },
  vibepollo: { title: "Streaming (Vibepollo)", icon: "stream", page: "streaming" },
  deck: { title: "Steam Deck", icon: "deck", page: "deck" },
  sgdb: { title: "Artwork (SteamGridDB)", icon: "sgdb", page: "library" },
  folder: { title: "Games folder", icon: "folder", page: "library" },
};

export const OVERVIEW_ORDER = ["steam", "vibepollo", "deck", "sgdb", "folder"];

/** @param {Row} row */
export function overviewAction(row) {
  if (row.ok) return null;
  if (row.id === "vibepollo") return { label: "Sign in", primary: true };
  if (row.off) return { label: "Connect", primary: true };
  return { label: "Fix", primary: true };
}

/** @param {Row[]} rows */
export const setupComplete = (rows) => rows.every((row) => row.ok || row.optional);
