import { iconTile } from "./icons.js";
import { toast } from "./activity.js";

/** @typedef {() => unknown} Action */
/** @typedef {[label: string, action: Action, danger?: boolean]} Link */

/** @param {HTMLButtonElement} button @param {Action} action @param {(() => unknown) | undefined} after */
async function run(button, action, after) {
  button.disabled = true;
  try {
    const reply = await action();
    if (typeof reply === "string") toast(reply);
  } catch (error) {
    toast(String(error), "bad");
  } finally {
    button.disabled = false;
    after?.();
  }
}

/** @param {string} title @param {Link} link @param {(() => unknown) | undefined} after */
function textButton(title, [label, action, danger], after) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "text-button" + (danger ? " danger" : "");
  button.textContent = label;
  button.setAttribute("aria-label", label + " · " + title);
  button.onclick = () => run(button, action, after);
  return button;
}

/**
 * A status card: icon, title, state chip, one line, optional details and actions.
 * @param {{ id?: string, title: string, icon: string, status: { label: string, tone: string }, line: string,
 *   primary?: { label: string, run: Action, primary?: boolean } | null, links?: Link[], details?: [string, string][], after?: () => unknown }} card
 */
export function statusCard({ id, title, icon, status, line, primary, links = [], details = [], after }) {
  const box = document.createElement("article");
  box.className = "status-card";
  if (id) box.dataset.card = id;
  const tile = iconTile(icon);
  tile.classList.add("integration-icon");
  const body = document.createElement("div");
  body.className = "status-body";
  const head = document.createElement("div");
  head.className = "status-head";
  const name = document.createElement("h5");
  name.textContent = title;
  const chip = document.createElement("span");
  chip.className = "state-chip";
  chip.dataset.tone = status.tone;
  chip.textContent = status.label;
  head.append(name, chip);
  const text = document.createElement("p");
  text.className = "status-line";
  text.textContent = line;
  body.append(head, text);
  if (details.length) {
    const fold = document.createElement("details");
    fold.className = "status-details";
    const summary = document.createElement("summary");
    summary.textContent = "Details";
    const list = document.createElement("dl");
    for (const [label, value] of details) {
      const term = document.createElement("dt");
      term.textContent = label;
      const detail = document.createElement("dd");
      detail.textContent = value;
      list.append(term, detail);
    }
    fold.append(summary, list);
    body.append(fold);
  }
  const actions = document.createElement("div");
  actions.className = "status-actions";
  if (primary) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = primary.primary === false ? "secondary-button small" : "play small";
    button.textContent = primary.label;
    button.setAttribute("aria-label", primary.label + " · " + title);
    button.onclick = () => run(button, primary.run, after);
    actions.append(button);
  }
  actions.append(...links.map((item) => textButton(title, item, after)));
  box.append(tile, body, actions);
  return box;
}
