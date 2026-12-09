import { searchGroups, flatResults, moveActive } from "./search-model.js";
import { searchIndex, openSettingByName } from "./settings.js";
import { byId, gameKey } from "./common.js";
import { store } from "./live.js";
import { toast } from "./activity.js";

const input = byId("home-search");
const panel = byId("search-results");
/** @type {import("./search-model.js").Item[]} */
let results = [];
let active = -1;

function close() {
  panel.hidden = true;
  input.setAttribute("aria-expanded", "false");
  input.removeAttribute("aria-activedescendant");
}

/** @param {number} index */
function highlight(index) {
  active = index;
  for (const row of panel.querySelectorAll(".search-option")) row.setAttribute("aria-selected", String(Number(row.dataset.index) === active));
  const row = panel.querySelector(`[data-index="${active}"]`);
  if (row) {
    input.setAttribute("aria-activedescendant", row.id);
    row.scrollIntoView({ block: "nearest" });
  } else input.removeAttribute("aria-activedescendant");
}

function paint() {
  const games = store.get().games.map((game) => ({ key: gameKey(game), name: game.name }));
  const groups = searchGroups(input.value, games, searchIndex());
  results = flatResults(groups);
  active = -1;
  if (!results.length) return close();
  let index = 0;
  const nodes = [];
  for (const group of groups) {
    const heading = document.createElement("div");
    heading.className = "search-group";
    heading.setAttribute("role", "presentation");
    heading.textContent = group.title;
    nodes.push(heading);
    for (const item of group.items) {
      const row = document.createElement("div");
      row.className = "search-option";
      row.id = "search-option-" + index;
      row.dataset.index = String(index);
      row.setAttribute("role", "option");
      row.setAttribute("aria-selected", "false");
      const label = document.createElement("span");
      label.className = "search-label";
      label.textContent = item.label;
      label.title = item.label;
      row.append(label);
      if (item.detail) {
        const detail = document.createElement("span");
        detail.className = "search-detail";
        detail.textContent = item.detail;
        row.append(detail);
      }
      const position = index;
      row.onmousedown = (event) => event.preventDefault();
      row.onmousemove = () => active !== position && highlight(position);
      row.onclick = () => choose(results[position]);
      nodes.push(row);
      index++;
    }
  }
  panel.replaceChildren(...nodes);
  panel.hidden = false;
  input.setAttribute("aria-expanded", "true");
}

/** @param {import("./search-model.js").Item | undefined} item */
async function choose(item) {
  if (!item) return;
  close();
  try {
    if (item.kind === "game") return (await import("./library.js")).openGame(item.key ?? "");
    input.value = "";
    input.dispatchEvent(new Event("input"));
    close();
    input.blur();
    await openSettingByName(item.label);
  } catch (error) {
    toast(String(error), "bad");
  }
}

input.setAttribute("role", "combobox");
input.setAttribute("aria-controls", "search-results");
input.setAttribute("aria-autocomplete", "list");
input.setAttribute("aria-expanded", "false");
input.addEventListener("input", paint);
input.addEventListener("focus", () => input.value && paint());
input.addEventListener("blur", close);
input.addEventListener("keydown", (/** @type {KeyboardEvent} */ event) => {
  if (panel.hidden) return;
  if (event.key === "ArrowDown" || event.key === "ArrowUp") highlight(moveActive(active, results.length, event.key === "ArrowDown" ? 1 : -1));
  else if (event.key === "Enter") choose(results[Math.max(active, 0)]);
  else if (event.key === "Escape") return close();
  else return;
  event.preventDefault();
  event.stopImmediatePropagation();
});
