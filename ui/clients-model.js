/** @typedef {import("./bindings").Client} Client */

/** @type {Record<string, number>} */
export const BITS = {
  controller: 256,
  touch: 512,
  pen: 1024,
  mouse: 2048,
  keyboard: 4096,
  clipboardSet: 65536,
  clipboardRead: 131072,
  fileUpload: 262144,
  fileDownload: 524288,
  serverCommand: 1048576,
  list: 16777216,
  view: 33554432,
  launch: 67108864,
};

/** @type {{ title: string, items: [string, string, string][] }[]} */
export const GROUPS = [
  {
    title: "Actions",
    items: [
      ["list", "List apps", "Shows this PC's apps on the client."],
      ["view", "View apps", "Watches a stream that is already running."],
      ["launch", "Launch apps", "Starts apps and streams them."],
    ],
  },
  {
    title: "Operations",
    items: [
      ["clipboardSet", "Set clipboard", "Pastes the client's clipboard on this PC."],
      ["clipboardRead", "Read clipboard", "Copies this PC's clipboard to the client."],
      ["serverCommand", "Server commands", "Runs the server commands set up in Vibepollo."],
      ["fileUpload", "Upload files", "Sends files from the client to this PC."],
      ["fileDownload", "Download files", "Sends files from this PC to the client."],
    ],
  },
  {
    title: "Inputs",
    items: [
      ["controller", "Controller", "Gamepads on the client control games."],
      ["touch", "Touch", "Touch screens on the client send touches."],
      ["pen", "Pen", "Pens and styluses on the client."],
      ["mouse", "Mouse", "The client's mouse or trackpad moves the pointer."],
      ["keyboard", "Keyboard", "The client's keyboard types on this PC."],
    ],
  },
];

/** @param {string[]} names */
const sum = (names) => names.reduce((total, name) => total + BITS[name], 0);
export const ALL = sum(Object.keys(BITS));
/** @type {Record<string, number>} */
export const PRESETS = {
  streaming: sum(["list", "view", "launch", "controller", "touch", "pen", "mouse", "keyboard"]),
  full: ALL,
};
/** @type {Record<string, string>} */
export const PRESET_LABELS = { streaming: "Game streaming (recommended)", full: "Full access" };

/** @param {number} perm @param {string} name */
export const has = (perm, name) => (perm & BITS[name]) !== 0;

/** @param {number} perm @param {string} name @param {boolean} on */
export function toggle(perm, name, on) {
  const bit = BITS[name];
  return ((on ? perm | bit : perm & ~bit) & ALL) >>> 0;
}

/** @param {number} perm @returns {string | null} */
export function presetOf(perm) {
  const masked = perm & ALL;
  return Object.keys(PRESETS).find((name) => PRESETS[name] === masked) ?? null;
}

/** @param {Pick<Client, "connected" | "lastSeen">} client @param {number} [now] */
export function lastSeen(client, now = Date.now()) {
  if (client.connected) return "Online now";
  if (!client.lastSeen) return "Never";
  const minutes = Math.max(0, Math.round((now - client.lastSeen) / 60000));
  if (minutes < 1) return "Just now";
  if (minutes < 60) return minutes + (minutes === 1 ? " minute ago" : " minutes ago");
  const hours = Math.round(minutes / 60);
  if (hours < 24) return hours + (hours === 1 ? " hour ago" : " hours ago");
  const days = Math.round(hours / 24);
  if (days < 30) return days + (days === 1 ? " day ago" : " days ago");
  return new Date(client.lastSeen).toLocaleDateString();
}

/** @param {string} text */
export function validMode(text) {
  const mode = text.trim();
  if (!mode) return true;
  const parts = mode.split("x");
  return parts.length >= 2 && parts.length <= 3 && parts.every((part) => /^[0-9.]+$/.test(part));
}

/** @param {Pick<Client, "perm">} client */
export function summary(client) {
  const preset = presetOf(client.perm);
  if (preset) return PRESET_LABELS[preset];
  const count = Object.keys(BITS).filter((name) => has(client.perm, name)).length;
  return count ? "Custom · " + count + " of " + Object.keys(BITS).length + " permissions" : "No permissions";
}

/** @param {Client[]} clients */
export function sortClients(clients) {
  return [...clients].sort(
    (a, b) => Number(b.connected) - Number(a.connected) || (b.lastSeen ?? 0) - (a.lastSeen ?? 0) || a.name.localeCompare(b.name),
  );
}

export const ACCESS_CHOICES = [
  { id: "streaming", label: "Game streaming", note: "Play games with a controller, mouse and keyboard." },
  { id: "full", label: "Full access", note: "Also clipboard, files and server commands." },
];

/** @param {number} perm */
export function accessLabel(perm) {
  const preset = presetOf(perm);
  return preset === "streaming" ? "Game streaming" : preset === "full" ? "Full access" : "Custom";
}

/** @param {Client} client @param {number} [now] */
export function rowView(client, now = Date.now()) {
  const seen = lastSeen(client, now);
  return {
    name: client.name || "Unnamed client",
    online: !!client.connected,
    status: client.connected ? "Online" : "Offline · " + (seen === "Never" ? "never seen" : "seen " + seen.toLowerCase()),
    access: accessLabel(client.perm),
    actions: ["manage"],
  };
}

export const UNPAIR_UNDOABLE = false;

/** @param {Client} client */
export function sheetView(client) {
  return {
    name: client.name || "Unnamed client",
    access: presetOf(client.perm) ?? "custom",
    choices: ACCESS_CHOICES.map((choice) => choice.id),
    customizeOpen: false,
    sections: ["Access", "Customize", "Display", "Device"],
    customize: [...GROUPS.flatMap((group) => group.items.map(([bit]) => bit)), "allowClientCommands"],
    display: ["displayMode"],
    displayOpen: false,
    device: ["name", "unpair"],
    danger: "Unpair",
    unpairConfirm: !UNPAIR_UNDOABLE,
  };
}
