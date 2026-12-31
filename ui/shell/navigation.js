import { byId } from "../common.js";
import { reveal } from "./motion.js";

const compact = matchMedia("(max-width: 760px)");
let desktopHidden = localStorage.getItem("fit.sidebar") === "hidden";
let drawerOpen = false;

function update() {
  const hidden = compact.matches ? !drawerOpen : desktopHidden;
  const button = byId("collapse");
  const label = hidden ? "Show sidebar" : "Hide sidebar";
  button.setAttribute("aria-expanded", String(!hidden));
  button.setAttribute("aria-label", label);
  button.title = label;
  document.body.classList.toggle("collapsed", hidden);
  document.body.classList.toggle("drawer-open", drawerOpen);
  const main = document.querySelector("main");
  if (main) main.inert = drawerOpen;
  byId("nav-shade").hidden = !drawerOpen;
  // The same controls and event handlers remain available at every width.
  const destination = byId(hidden || compact.matches ? "compact-tools" : "sidebar-tools");
  const tools = byId("app-tools");
  if (tools.parentElement !== destination) destination.append(tools);
}

export function dismissNavigation() {
  if (!drawerOpen) return;
  drawerOpen = false;
  update();
  byId("collapse").focus({ preventScroll: true });
}

export function initializeNavigation() {
  const button = byId("collapse");
  button.onclick = () => {
    if (compact.matches) {
      if (drawerOpen) return dismissNavigation();
      drawerOpen = true;
      update();
      /** @type {HTMLElement | null} */ (byId("game-index").querySelector(".nav-row"))?.focus({ preventScroll: true });
      return;
    }
    desktopHidden = !desktopHidden;
    update();
    reveal(document.querySelector("main"), desktopHidden ? -1 : 1);
    localStorage.setItem("fit.sidebar", desktopHidden ? "hidden" : "shown");
  };
  byId("nav-shade").onclick = dismissNavigation;
  document.querySelector(".titlebar")?.addEventListener("click", (event) => {
    if (event.target instanceof Element && !event.target.closest("#collapse")) dismissNavigation();
  }, true);
  document.addEventListener("keydown", (event) => {
    if (!drawerOpen || document.querySelector("dialog[open], [role=menu]:not([hidden])")) return;
    if (event.target instanceof HTMLInputElement) return;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopImmediatePropagation();
      dismissNavigation();
    } else if (event.key === "/" || ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k")) {
      dismissNavigation();
    }
  }, true);
  compact.addEventListener("change", () => {
    const focused = byId("sidebar").contains(document.activeElement);
    drawerOpen = false;
    update();
    if (focused && document.body.classList.contains("collapsed")) button.focus({ preventScroll: true });
  });
  update();
}
