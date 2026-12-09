// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
export function initializeTitlebar() {
  if (window.__TAURI_INTERNALS__ && /Windows NT 10/.test(navigator.userAgent)) document.documentElement.classList.add("mica");
  const appWindow = window.__TAURI__.window.getCurrentWindow();
  const maximize = document.getElementById("maximize");

  async function syncMaximizeButton() {
    const maximized = await appWindow.isMaximized();
    const label = maximized ? "Restore window" : "Maximize";
    maximize.dataset.restored = String(!maximized);
    maximize.setAttribute("aria-label", label);
    maximize.title = label;
  }

  document.getElementById("minimize").onclick = () => appWindow.minimize();
  maximize.onclick = async () => {
    await appWindow.toggleMaximize();
    await syncMaximizeButton();
  };
  document.getElementById("close-window").onclick = () => appWindow.close();
  appWindow.onResized(syncMaximizeButton);
  syncMaximizeButton();
}
