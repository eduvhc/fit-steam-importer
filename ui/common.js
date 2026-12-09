const QUIET = new Set(["library_snapshot", "activity_record", "settings_get", "game_menu_state", "library_hero_art", "collections_view", "deck_last_run", "settings_integrations", "clients_list", "deck_exclusions"]);

/** An error from a Fit command: `kind` (busy, io, json, network, message) and the plain `message`. */
export class FitError extends Error {
  constructor({ kind, message }) {
    super(message);
    this.kind = kind;
  }
  toString() {
    return this.message;
  }
}

const asFitError = (error) => (error && typeof error === "object" && typeof error.kind === "string" && typeof error.message === "string" ? new FitError(error) : error);

export function invoke(command, args) {
  const reply = window.__TAURI__.core.invoke(command, args).catch((error) => {
    throw asFitError(error);
  });
  const button = QUIET.has(command) ? null : globalThis.document?.activeElement?.closest?.("button, [role=menuitem]");
  if (!button?.classList) return reply;
  button.classList.add("pending");
  button.setAttribute("aria-busy", "true");
  const done = () => {
    button.classList.remove("pending");
    button.removeAttribute("aria-busy");
  };
  reply.then(done, done);
  return reply;
}
export const byId = (id) => document.getElementById(id);
export const gameKey = (game) => (game.app_id != null ? "app:" + game.app_id : game.target || game.folder);

export async function confirmAction(heading, copy, accept = "Remove", items = []) {
  const dialog = byId("confirm-dialog");
  byId("confirm-heading").textContent = heading;
  byId("confirm-copy").textContent = copy;
  byId("confirm-accept").textContent = accept;
  byId("confirm-list").replaceChildren(
    ...items.map((text) => {
      const item = document.createElement("li");
      item.textContent = text;
      return item;
    }),
  );
  byId("confirm-list").hidden = !items.length;
  dialog.returnValue = "";
  const closed = new Promise((resolve) => dialog.addEventListener("close", resolve, { once: true }));
  dialog.showModal();
  byId("confirm-accept").focus();
  await closed;
  return dialog.returnValue === "accept";
}
