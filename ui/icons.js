export const ICON_FILES = {
  steam: "steam",
  deck: "steamdeck",
  stream: "fluent-cast",
  vibepollo: "stream-host",
  "vibepollo-logo": "stream-host",
  moonlight: "stream-client",
  attention: "fluent-warning",
  game: "fluent-games",
  library: "fluent-library",
  collections: "fluent-collections",
  covers: "fluent-image",
  system: "fluent-settings",
  sync: "fluent-arrow-sync",
  uninstall: "fluent-delete",
  good: "fluent-checkmark-circle",
  check: "fluent-checkmark",
  info: "fluent-info",
  folder: "fluent-folder",
  drive: "fluent-hard-drive",
  sgdb: "fluent-image-search",
  desktop: "fluent-desktop",
  tv: "fluent-tv",
  phone: "fluent-phone",
  stream_client: "fluent-cast",
  history: "fluent-history",
  search: "fluent-search",
  sidebar: "fluent-panel-left",
  minimize: "fluent-subtract",
  maximize: "fluent-maximize",
  close: "fluent-dismiss",
};

/** @param {string} name */
export const iconUrl = (name) => "icons/" + (/** @type {Record<string, string>} */ (ICON_FILES)[name] || ICON_FILES.info) + ".svg";

/** @param {string} name @param {string} [className] */
export function icon(name, className = "") {
  const node = document.createElement("span");
  node.className = ("icon " + className).trim();
  node.dataset.icon = name;
  node.setAttribute("aria-hidden", "true");
  node.style.setProperty("--icon", 'url("' + iconUrl(name) + '")');
  return node;
}

/** @param {string} name @param {string} [label] */
export function iconTile(name, label = "") {
  const tile = document.createElement("span");
  tile.className = "icon-tile";
  tile.dataset.icon = name;
  if (label) tile.title = label;
  tile.append(icon(name));
  return tile;
}

/** @param {{ name?: string, device?: string, platform?: string }} client */
export function deviceIcon(client) {
  const text = [client.name, client.device, client.platform].filter(Boolean).join(" ").toLowerCase();
  if (/deck|steamos/.test(text)) return "deck";
  if (/android|iphone|ios|phone|pixel|galaxy/.test(text)) return "phone";
  if (/tv|shield|tizen|webos|apple tv|fire/.test(text)) return "tv";
  if (/ipad|tablet/.test(text)) return "phone";
  return "desktop";
}
