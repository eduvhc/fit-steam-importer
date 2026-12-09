// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { toast, undoToast } from "./activity.js";
import { checkForUpdates } from "./updates.js";
import { statusCard } from "./status-card.js";
import { PAGES, STATUS, DEEP_LINKS, resolvePage, searchSettings } from "./settings-model.js";
import { relativeTime } from "./activity-model.js";
import { account, signIn, signOut, onAccountChange } from "./account.js";
import { renderClients } from "./clients.js";
import { openLastRun } from "./deck-run.js";
import { invoke, byId, confirmAction } from "./common.js";

const dialog = byId("settings-dialog");
const listeners = new Set();
let current = {};
let saved = {};
let undoBase = null;
let undoTimer = null;

export const settings = () => current;
export const onSettingsChange = (listener) => listeners.add(listener);

function apply() {
  document.documentElement.style.setProperty("--cover", current.coverSize + "px");
  document.body.classList.toggle("no-badges", !current.showBadges);
  byId("about-games").textContent = current.gamesFolder;
  for (const listener of listeners) listener(current);
}

function fillExtraFolders() {
  const folders = current.extraGameFolders || [];
  byId("extra-folders-row").hidden = !folders.length;
  byId("extra-folders").replaceChildren(
    ...folders.map((folder) => {
      const item = document.createElement("li");
      const path = document.createElement("code");
      path.textContent = folder;
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "secondary-button small";
      remove.textContent = "Remove";
      remove.setAttribute("aria-label", "Stop scanning " + folder);
      remove.onclick = () => updateSettings({ extraGameFolders: folders.filter((item) => item !== folder) });
      item.append(path, remove);
      return item;
    }),
  );
}

function fill() {
  fillExtraFolders();
  for (const control of dialog.querySelectorAll("[data-setting]")) {
    const value = current[control.dataset.setting];
    if (control.type === "checkbox") control.checked = !!value;
    else control.value = String(value);
  }
}

async function save(restoring = false) {
  const before = undoBase ?? saved;
  try {
    current = await invoke("settings_save", { settings: current });
    saved = structuredClone(current);
    if (!restoring) offerSettingsUndo(before);
    showSaved();
    fill();
    apply();
  } catch (error) {
    toast(String(error), "bad");
  }
}

export async function loadSettings() {
  current = await invoke("settings_get");
  saved = structuredClone(current);
  fill();
  apply();
}

for (const control of dialog.querySelectorAll("[data-setting]")) {
  control.addEventListener("change", () => {
    const value =
      control.type === "checkbox" ? control.checked : "number" in control.dataset ? Number(control.value) : control.value;
    current = { ...current, [control.dataset.setting]: value };
    save();
  });
  if (control.type === "range")
    control.addEventListener("input", () =>
      document.documentElement.style.setProperty("--cover", control.value + "px"),
    );
}

let savedTimer;
function showSaved() {
  const badge = byId("settings-saved");
  badge.textContent = "Saved";
  badge.classList.add("visible");
  clearTimeout(savedTimer);
  savedTimer = setTimeout(() => badge.classList.remove("visible"), 1600);
}

for (const button of dialog.querySelectorAll(".stepper-button")) {
  button.onclick = () => {
    const input = button.parentElement.querySelector("input");
    const next = Math.min(Number(input.max), Math.max(Number(input.min), Number(input.value || 0) + Number(button.dataset.step)));
    if (next === Number(input.value)) return;
    input.value = String(next);
    input.dispatchEvent(new Event("change"));
  };
}

const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

function flash(target) {
  const row = target.closest(".setting, .status-card, .key-form, .settings-group") || target;
  for (const fold of [row.closest("details"), target.closest("details")]) if (fold) fold.open = true;
  row.scrollIntoView({ block: "center", behavior: reducedMotion() ? "auto" : "smooth" });
  target.focus({ preventScroll: true });
  row.classList.remove("flash");
  void row.offsetWidth;
  row.classList.add("flash");
  setTimeout(() => row.classList.remove("flash"), 1200);
}

export async function goToSetting(page, selector) {
  await openSettings(page);
  const panel = dialog.querySelector('.settings-panel[data-panel="' + resolvePage(page) + '"]');
  const target = panel?.querySelector(selector) || dialog.querySelector(selector);
  if (!target) return;
  const owner = target.closest(".settings-panel");
  if (owner && owner !== panel) await showPanel(owner.dataset.panel);
  flash(target);
}

export const openLink = (name) => {
  const [page, selector] = DEEP_LINKS[name] || ["overview", null];
  return selector ? goToSetting(page, selector) : openSettings(page);
};

let shownPage = "overview";

async function showPanel(name) {
  const page = resolvePage(name);
  shownPage = page;
  for (const button of dialog.querySelectorAll(".settings-nav [data-panel]"))
    button.toggleAttribute("aria-current", button.dataset.panel === page);
  for (const panel of dialog.querySelectorAll(".settings-panel")) panel.hidden = panel.dataset.panel !== page;
  dialog.querySelector(".settings-body").scrollTop = 0;
  if (page === "overview") return (await import("./setup.js")).renderOverview();
  if (page === "streaming") return Promise.all([renderCards(), renderClients()]);
  if (page === "deck") return Promise.all([renderCards(), renderExclusions()]);
  return renderCards();
}

export async function openSettings(panel = "overview") {
  const shown = showPanel(panel);
  if (!dialog.open) dialog.showModal();
  const active = dialog.querySelector(".settings-nav [aria-current]");
  if (dialog.contains(document.activeElement) && document.activeElement.closest(".settings-nav") && document.activeElement !== active) active?.focus({ preventScroll: true });
  await shown;
}

dialog.querySelector(".settings-nav").onclick = (event) => {
  const button = event.target.closest("button[data-panel]");
  if (!button) return;
  showPanel(button.dataset.panel);
};
byId("close-settings").onclick = () => dialog.close();
byId("open-settings").onclick = () => openSettings();
for (const button of dialog.querySelectorAll("[data-open]"))
  button.onclick = () => invoke("settings_open_location", { kind: button.dataset.open }).catch((error) => toast(String(error), "warn"));
byId("settings-clear-activity").onclick = async () =>
  (await confirmAction("Clear history?", "Every entry is removed from recent activity and game pages. The technical log is kept.", "Clear history")) &&
  invoke("activity_clear").then(() => toast("History cleared.")).catch((error) => toast(String(error), "bad"));

byId("open-fix-all").onclick = () => {
  dialog.close();
  import("./fix-all.js").then((module) => module.openFixAll());
};
byId("vibepollo-force-sync").onclick = () =>
  invoke("vibepollo_force_sync").then(() => toast("Vibepollo is reading the Steam library again."), (error) => toast(String(error), "bad"));
byId("deck-remove-all").onclick = async () => {
  if (!(await confirmAction("Remove everything from the Deck?", "Every shortcut Fit put on the Steam Deck is deleted. The Deck's own games stay. Sync again to put them back.", "Remove all"))) return;
  invoke("deck_sync", { remove: true }).then(() => toast("Removing Fit's shortcuts from the Steam Deck…"), (error) => toast(String(error), "bad"));
};
byId("sgdb-key-form").onsubmit = async (event) => {
  event.preventDefault();
  const button = event.target.querySelector("button");
  button.disabled = true;
  try {
    await invoke("sgdb_save_key", { key: byId("sgdb-key").value });
    byId("sgdb-key").value = "";
    toast("SteamGridDB key saved.");
    renderCards();
  } catch (error) {
    toast(String(error), "bad");
  } finally {
    button.disabled = false;
  }
};

const deckOnline = async () => (await import("./live.js")).store.get().deckOnline;

async function lastRunLine() {
  try {
    const run = await invoke("deck_last_run");
    if (!run) return "No sync yet.";
    const outcome = run.outcome === "ok" || run.outcome === "done" ? "finished" : run.outcome;
    return "Last sync " + relativeTime(run.started).toLowerCase() + " · " + outcome + ".";
  } catch {
    return "";
  }
}

function factList(target, facts) {
  target.replaceChildren(
    ...facts.flatMap(([label, value]) => {
      const term = document.createElement("dt");
      term.textContent = label;
      const detail = document.createElement("dd");
      detail.textContent = value;
      return [term, detail];
    }),
  );
}

const CARD_RUN = {
  "deck-test": () => invoke("deck_test"),
  "deck-last": () => openLastRun(),
  "vibepollo-sign-out": () => signOut(),
  "sgdb-remove": () => invoke("sgdb_remove_key").then(() => "SteamGridDB key removed."),
};

export async function runCardAction(id) {
  const reply = await CARD_RUN[id]?.();
  if (typeof reply === "string") toast(reply);
  if (byId("settings-dialog")?.open) renderCards();
}

export async function renderCards() {
  const [info, online, last] = await Promise.all([invoke("settings_integrations").catch(() => ({})), deckOnline(), lastRunLine()]);
  const refresh = () => renderCards();
  byId("streaming-card").replaceChildren(
    statusCard({
      id: "vibepollo",
      title: "Vibepollo",
      icon: "stream",
      status: info.vibepolloUser ? STATUS.good : STATUS.warn,
      line: info.vibepolloUser ? "Signed in as " + info.vibepolloUser : "Sign in to stream games to the TV and the Deck.",
      primary: info.vibepolloUser
        ? { label: "Test", run: () => invoke("vibepollo_test") }
        : { label: "Sign in", run: () => signIn() },
      links: info.vibepolloUser ? [["Sign out", () => signOut(), true]] : [],
      after: refresh,
    }),
  );
  const deckStatus = !current.deckEnabled ? STATUS.off : online === true ? STATUS.good : STATUS.warn;
  const where = (current.deckUser || "deck") + "@" + (current.deckHost || "–");
  byId("deck-card").replaceChildren(
    statusCard({
      id: "deck",
      title: "Steam Deck",
      icon: "deck",
      status: deckStatus,
      line: !current.deckEnabled
        ? "Off · turn it on below."
        : (online === true ? "Online at " + where : online === false ? "Not reachable at " + where : "Checking " + where + "…"),
      primary: current.deckEnabled
        ? { label: "Sync now", run: () => invoke("deck_sync", { remove: false }).then(() => "Updating the Deck with your streaming games…") }
        : { label: "Connect", run: () => goToSetting("deck", '[data-setting="deckEnabled"]') },
      links: current.deckEnabled ? [["Test connection", () => invoke("deck_test")], ["Last sync", () => openLastRun()]] : [],
      after: refresh,
    }),
  );
  byId("sgdb-key-form").hidden = !!info.sgdbKey;
  byId("sgdb-card").replaceChildren(
    statusCard({
      id: "sgdb",
      title: "SteamGridDB",
      icon: "sgdb",
      status: info.sgdbKey ? STATUS.good : STATUS.off,
      line: info.sgdbKey ? "More covers to choose from." : "Optional · a free key from steamgriddb.com adds more covers.",
      primary: info.sgdbKey ? { label: "Test", run: () => invoke("sgdb_test") } : null,
      links: info.sgdbKey ? [["Remove key", () => invoke("sgdb_remove_key").then(() => "SteamGridDB key removed."), true]] : [],
      after: refresh,
    }),
  );
  factList(byId("vibepollo-details"), [["Web UI address", info.vibepolloUrl || "–"], ["Password stored in", "Windows Credential Manager"]]);
  factList(
    byId("steam-details"),
    info.steam
      ? [["Steam install folder", info.steam.path], ["Signed-in Steam account", info.steam.account], ["Shortcut file", info.steam.shortcuts]]
      : [["Steam", info.steamError || "Steam was not found."]],
  );
}

export const renderIntegrations = renderCards;

function settingsIndex() {
  const pages = Object.fromEntries(PAGES.map(([id, name]) => [id, name]));
  const entries = [];
  for (const panel of dialog.querySelectorAll(".settings-panel")) {
    const page = panel.dataset.panel;
    for (const row of panel.querySelectorAll(".setting")) {
      const name = row.querySelector(".setting-name, label")?.textContent.trim();
      if (!name) continue;
      const control = row.querySelector("[data-setting], button, input, select");
      entries.push({ page, pageName: pages[page], name, description: row.querySelector(".setting-note")?.textContent.trim() || "", key: control?.dataset.setting || "", row });
    }
    for (const [card, name, description] of [["#streaming-card", "Vibepollo sign in", "Signed in as, Test connection, Sign out"], ["#clients-list", "Devices", "Paired Moonlight clients and their permissions"], ["#deck-card", "Steam Deck connection", "Sync now, Test connection, last sync steps"], ["#sgdb-key", "SteamGridDB key", "API key, Test, Remove"], ["#steam-details", "Steam install paths", "Install folder, signed-in account, shortcut file"]])
      if (panel.querySelector(card)) entries.push({ page, pageName: pages[page], name, description, key: card, row: panel.querySelector(card) });
  }
  return entries;
}

export const searchIndex = () => settingsIndex().map(({ page, pageName, name, description, key }) => ({ page, pageName, name, description, key }));

export async function openSettingByName(name) {
  const entry = settingsIndex().find((item) => item.name === name);
  if (!entry) return openSettings();
  await openSettings(entry.page);
  flash(entry.row.querySelector("[data-setting], input, select, button") || entry.row);
}

async function renderExclusions() {
  const list = byId("deck-excluded");
  try {
    const items = await invoke("deck_exclusions");
    list.replaceChildren(
      ...items.map((entry) => {
        const row = document.createElement("li");
        const name = document.createElement("span");
        name.textContent = entry.title;
        const reason = document.createElement("span");
        reason.className = "excluded-reason";
        reason.textContent = entry.reason;
        const restore = document.createElement("button");
        restore.type = "button";
        restore.textContent = "Restore";
        restore.onclick = async () => {
          try {
            current = await invoke("deck_exclude", { title: entry.title, key: entry.key ?? null, exclude: false });
            fill();
            apply();
            renderExclusions();
          } catch (error) {
            toast(String(error), "bad");
          }
        };
        row.append(name, reason, restore);
        return row;
      }),
    );
    if (!items.length) list.replaceChildren(Object.assign(document.createElement("li"), { className: "excluded-empty", textContent: "Nothing is excluded." }));
  } catch (error) {
    list.replaceChildren(Object.assign(document.createElement("li"), { className: "excluded-empty", textContent: String(error) }));
  }
}

byId("collections-sync-pc").onclick = () =>
  invoke("collections_sync_pc").then((message) => toast(message), (error) => toast(String(error), "bad"));

onAccountChange(() => {
  if (dialog.open) renderCards();
});
account();
window.__TAURI__.app.getVersion().then((version) => (byId("about-version").textContent = "v" + version));
byId("check-updates").onclick = () => checkForUpdates();

function offerSettingsUndo(before) {
  undoBase = before;
  clearTimeout(undoTimer);
  undoTimer = setTimeout(() => (undoBase = null), 8000);
  for (const item of document.querySelectorAll('#toasts .toast[data-key^="undo|Setting changed"]')) item.remove();
  undoToast("Setting changed", async () => {
    clearTimeout(undoTimer);
    undoBase = null;
    current = structuredClone(before);
    fill();
    await save(true);
  });
}

export async function updateSettings(patch) {
  current = { ...current, ...patch };
  fill();
  await save();
}

// Live: the Deck and service cards follow presence changes while Settings is open.
import("./live.js").then(({ store }) => {
  let last = "";
  store.subscribe((state) => {
    const now = [state.deckOnline, state.steamRunning, state.vibepolloUp, state.networkOnline].join("|");
    if (now === last) return;
    last = now;
    if (byId("settings-dialog").open) renderCards().catch(() => {});
  });
});

// Every select is named by its row's visible setting name (WCAG: form controls need a name).
for (const select of document.querySelectorAll("#settings-dialog select:not([aria-label]):not([id])")) {
  const name = select.closest(".setting")?.querySelector(".setting-name")?.textContent.trim();
  if (name) select.setAttribute("aria-label", name);
}
