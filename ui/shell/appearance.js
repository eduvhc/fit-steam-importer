// Run before the first paint. The desktop preference belongs to this webview.
(() => {
  const key = "fit.appearance";
  const system = matchMedia("(prefers-color-scheme: dark)");
  const root = document.documentElement;
  let mode = "system";
  const update = () => {
    root.dataset.theme = mode === "system" ? (system.matches ? "dark" : "light") : mode;
    const radio = document.querySelector('input[name="appearance"][value="' + mode + '"]');
    if (radio instanceof HTMLInputElement) radio.checked = true;
  };
  const load = () => {
    let saved;
    try { saved = localStorage.getItem(key); } catch { /* use the OS preference */ }
    mode = saved === "light" || saved === "dark" ? saved : "system";
    update();
  };
  load();
  system.addEventListener("change", update);
  window.addEventListener("storage", (event) => {
    if (!event.key || event.key === key) load();
  });
  document.addEventListener("DOMContentLoaded", () => {
    update();
    document.querySelector("#appearance")?.addEventListener("change", ({ target }) => {
      if (!(target instanceof HTMLInputElement) || target.name !== "appearance") return;
      mode = target.value;
      update();
      try { localStorage.setItem(key, mode); } catch { /* keep this session's choice */ }
    });
  });
})();
