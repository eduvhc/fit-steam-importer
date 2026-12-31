// What the game page shows for Send to Deck: a copy of the game on the Deck that plays without the PC.

/** @param {number} count */
export function size(count) {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = Math.max(0, count || 0);
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return (unit >= 3 && value < 100 ? value.toFixed(1) : Math.round(value)) + " " + units[unit];
}

/**
 * @param {any} game
 * @param {{deckEnabled: boolean}} options
 * @returns {null | {state: string, title: string, detail: string, progress: number | null, actions: {id: string, label: string, danger?: boolean}[]}}
 */
export function copyView(game, { deckEnabled }) {
  if (!game || !deckEnabled || game.app_id != null || !game.target || !/\.exe$/i.test(game.target)) return null;
  const copy = game.deck_copy;
  const free = copy?.free ? " · " + size(copy.free) + " free on the Deck" : "";
  if (!copy)
    return {
      state: "none",
      title: "Offline play",
      detail: "Keep a local copy on your Steam Deck.",
      progress: null,
      actions: [{ id: "send", label: "Send to Deck" }],
    };
  switch (copy.state) {
    case "copying": {
      const progress = copy.pending > 0 ? Math.max(0, Math.min(1, (copy.done || 0) / copy.pending)) : 0;
      const checking = progress === 1 || (copy.note || "").startsWith("Checking");
      return {
        state: "copying",
        title: checking ? "Checking the copy" : copy.done ? "Copying to the Deck · " + Math.floor(progress * 100) + "%" : "Getting ready to copy",
        detail: copy.done ? size(copy.done) + " of " + size(copy.pending) + (copy.note ? " · " + copy.note : "") : copy.note || "Checking what the Deck already has",
        progress,
        actions: [{ id: "stop", label: "Stop" }],
      };
    }
    case "synced":
      return {
        state: "synced",
        title: "On the Deck and up to date",
        detail: size(copy.total) + free,
        progress: null,
        actions: [{ id: "verify", label: "Verify" }, { id: "remove", label: "Remove from Deck", danger: true }],
      };
    case "outdated":
      return {
        state: "outdated",
        title: copy.note || "Changed on the PC",
        detail: size(copy.pending) + " to send" + free,
        progress: null,
        actions: [{ id: "send", label: "Update now" }, { id: "remove", label: "Remove from Deck", danger: true }],
      };
    case "missing":
      return { state: "missing", title: "No longer on the PC", detail: copy.note, progress: null, actions: [{ id: "remove", label: "Remove from Deck", danger: true }] };
    case "failed":
      return { state: "failed", title: "The copy stopped", detail: copy.note, progress: null, actions: [{ id: "send", label: "Try again" }, { id: "remove", label: "Remove from Deck", danger: true }] };
    case "waiting":
      return { state: "waiting", title: "Waiting for the Deck", detail: copy.note, progress: null, actions: [{ id: "send", label: "Try again" }, { id: "remove", label: "Remove from Deck", danger: true }] };
    default:
      return { state: "checking", title: "Checking the copy on the Deck", detail: "", progress: null, actions: [] };
  }
}
