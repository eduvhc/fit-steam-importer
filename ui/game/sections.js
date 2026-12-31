import { byId } from "../common.js";

const tabs = Array.from(document.querySelectorAll("#game-sections [role=tab]"));
let activeGame = "";

/** @param {Element} next */
function select(next) {
  for (const tab of tabs) {
    const selected = tab === next;
    tab.setAttribute("aria-selected", String(selected));
    tab.setAttribute("tabindex", selected ? "0" : "-1");
    byId(tab.getAttribute("aria-controls") || "").hidden = !selected;
  }
}

for (const [index, tab] of tabs.entries()) {
  tab.addEventListener("click", () => select(tab));
  tab.addEventListener("keydown", (event) => {
    if (!(event instanceof KeyboardEvent)) return;
    let next;
    switch (event.key) {
      case "Home": next = 0; break;
      case "End": next = tabs.length - 1; break;
      case "ArrowLeft": next = (index + tabs.length - 1) % tabs.length; break;
      case "ArrowRight": next = (index + 1) % tabs.length; break;
      default: return;
    }
    event.preventDefault();
    event.stopPropagation();
    select(tabs[next]);
    if (tabs[next] instanceof HTMLElement) /** @type {HTMLElement} */ (tabs[next]).focus();
  });
}

/** Live updates keep the user's tab open. A different game starts at Connections.
 * @param {string} gameId */
export function showSections(gameId) {
  byId("game-sections").hidden = !gameId;
  if (gameId !== activeGame) select(tabs[0]);
  activeGame = gameId;
}
