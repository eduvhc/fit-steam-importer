import { toast } from "./activity.js";
import { settings } from "./settings.js";
import { copyView, size as sizeOf } from "./deck-copy-model.js";
import { icon } from "./icons.js";
import { invoke, byId, gameKey as key, confirmAction } from "./common.js";

/** @param {import("./bindings").Game | null} game */
export function renderCopy(game) {
  const box = byId("deck-copy");
  const view = copyView(game, { deckEnabled: !!settings().deckEnabled });
  box.hidden = !view;
  if (!view || !game) return box.replaceChildren();
  const current = box.querySelector("progress");
  if (current && box.dataset.game === key(game) && view.progress != null) {
    // Keep Stop focused and let the existing progress indicator interpolate.
    const title = box.querySelector(".deck-copy-text strong");
    const detail = box.querySelector(".deck-copy-text span");
    if (title && title.textContent !== view.title) title.textContent = view.title;
    if (detail && detail.textContent !== view.detail) detail.textContent = view.detail;
    updateProgress(current, view.progress, game.deck_copy?.pending, view.title);
    return;
  }
  box.dataset.game = key(game);
  box.dataset.state = view.state;
  const text = document.createElement("div");
  text.className = "deck-copy-text";
  const title = document.createElement("strong");
  title.textContent = view.title;
  const detail = document.createElement("span");
  detail.textContent = view.detail;
  text.append(title, detail);
  const actions = document.createElement("div");
  actions.className = "deck-copy-actions";
  for (const action of view.actions) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = action.danger ? "text-button danger" : "secondary-button";
    button.textContent = action.label;
    button.onclick = () => runCopy(action.id, game);
    actions.append(button);
  }
  const parts = [icon("deck", "copy-device"), text, actions];
  if (view.progress != null) {
    const bar = document.createElement("progress");
    bar.className = "deck-copy-bar";
    bar.max = 1;
    updateProgress(bar, view.progress, game.deck_copy?.pending, view.title);
    parts.push(bar);
  }
  box.replaceChildren(...parts);
}

/** @param {HTMLProgressElement} bar @param {number} value @param {number | undefined} pending @param {string} title */
function updateProgress(bar, value, pending, title) {
  if (pending && value < 1) bar.value = value;
  else bar.removeAttribute("value");
  bar.setAttribute("aria-label", title);
}

/** @param {string} id @param {import("./bindings").Game} game */
async function runCopy(id, game) {
  try {
    if (id === "send") await invoke("deck_copy_send", { key: key(game) });
    else if (id === "stop") await invoke("deck_cancel");
    else if (id === "verify") {
      toast("Checking every file of " + game.name + " on the Deck…");
      const damaged = await invoke("deck_copy_verify", { key: key(game) });
      toast(damaged ? damaged + " file(s) need repair. Sending them again…" : "Every file on the Deck matches the PC.", damaged ? "bad" : "good");
    }
    else if (id === "remove") {
      const size = game.deck_copy?.total ? " (" + sizeOf(game.deck_copy.total) + ")" : "";
      const sure = await confirmAction(
        "Remove " + game.name + " from the Deck?",
        "The copy on the Deck" + size + " and its shortcut are deleted, and Fit stops keeping it there. The game stays on your PC, and its streaming shortcut stays on the Deck. Sending it again copies everything once more.",
        "Remove from Deck",
      );
      if (!sure) return;
      toast("Removing " + game.name + " from the Deck…");
      await invoke("deck_copy_remove", { key: key(game) });
    }
  } catch (error) {
    toast(game.name + " · " + String(error), "bad");
  }
}
