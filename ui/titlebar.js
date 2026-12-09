import { byId } from "./common.js";

export function initializeTitlebar() {
  if ("__TAURI_INTERNALS__" in window && /Windows NT 10/.test(navigator.userAgent)) document.documentElement.classList.add("mica");
  const appWindow = window.__TAURI__.window.getCurrentWindow();
  const maximize = byId("maximize");

  async function syncMaximizeButton() {
    const maximized = await appWindow.isMaximized();
    const label = maximized ? "Restore window" : "Maximize";
    maximize.dataset.restored = String(!maximized);
    maximize.setAttribute("aria-label", label);
    maximize.title = label;
  }

  byId("minimize").onclick = () => appWindow.minimize();
  maximize.onclick = async () => {
    await appWindow.toggleMaximize();
    await syncMaximizeButton();
  };
  byId("close-window").onclick = () => appWindow.close();
  appWindow.onResized(syncMaximizeButton);
  syncMaximizeButton();
}
