import { checklist, setupComplete, OVERVIEW, OVERVIEW_ORDER, overviewAction } from "./setup-model.js";
import { statusOf } from "./settings-model.js";
import { statusCard } from "./status-card.js";
import { invoke, byId } from "./common.js";
import { settings, openSettings, goToSetting } from "./settings.js";
import { iconTile } from "./icons.js";
import { store } from "./live.js";
import { toast } from "./activity.js";

const dialog = byId("setup-dialog");
const SEEN = "setupChecklistSeen";
let integrations = {};
let folderKind = null;
let working = "";
let overviewSignature = "";

const ICONS = { steam: "steam", vibepollo: "stream", sgdb: "sgdb", deck: "deck", folder: "folder" };

async function refresh() {
  const [info, folder] = await Promise.all([
    invoke("integrations").catch(() => ({})),
    settings().gamesFolder ? invoke("inspect_drop", { path: settings().gamesFolder }).catch(() => null) : null,
  ]);
  integrations = info || {};
  folderKind = folder?.kind || null;
}

function rows() {
  const state = store.get();
  return checklist({ integrations, settings: settings(), deckOnline: state.deckOnline, folderKind, games: state.games.length });
}

const FIXES = {
  steam: async () => {
    await refresh();
    if (!integrations.steam) toast("Install Steam or sign in to it, then check again.", "warn");
  },
  vibepollo: async () => {
    const { signIn } = await import("./account.js");
    await signIn();
  },
  sgdb: () => {
    dialog.close();
    return goToSetting("library", "#sgdb-key");
  },
  deck: async () => {
    if (!settings().deckEnabled || !settings().deckHost) {
      dialog.close();
      return goToSetting("deck", '[data-setting="deckEnabled"]');
    }
    await invoke("deck_test");
  },
  folder: () => byId("browse").click(),
};

async function fix(id) {
  working = id;
  paint();
  try {
    await FIXES[id]();
  } catch (error) {
    toast(String(error), "bad");
  } finally {
    working = "";
    await refresh();
    paint();
  }
}

function row(item) {
  const line = document.createElement("li");
  line.className = "setup-row";
  line.dataset.state = item.ok ? "ok" : item.optional ? "optional" : "todo";
  const tile = iconTile(ICONS[item.id] || "game", item.label);
  const body = document.createElement("div");
  body.className = "setup-body";
  const title = document.createElement("strong");
  title.textContent = item.label;
  const status = document.createElement("span");
  status.className = "setup-status";
  status.textContent = item.status;
  body.append(title, status);
  const mark = document.createElement("span");
  mark.className = "setup-mark";
  mark.textContent = item.ok ? "✓" : item.optional ? "–" : "!";
  mark.setAttribute("aria-label", item.ok ? "Done" : item.optional ? "Optional" : "Needs you");
  line.append(tile, body, mark);
  if (!item.ok && item.fix) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = item.optional ? "secondary-button small" : "play small";
    button.textContent = working === item.id ? "Working…" : item.fix;
    button.disabled = !!working;
    button.setAttribute("aria-label", item.fix + " · " + item.label);
    button.onclick = () => fix(item.id);
    line.append(button);
  }
  return line;
}

function paint() {
  if (!dialog.open) return;
  const list = rows();
  byId("setup-steps").replaceChildren(...list.map(row));
  const done = setupComplete(list);
  const left = list.filter((item) => !item.ok && !item.optional).length;
  byId("setup-summary").textContent = done ? "Everything needed is set up." : left + (left === 1 ? " thing" : " things") + " left before Fit can do its job.";
}

export async function openSetup() {
  await refresh();
  if (!dialog.open) dialog.showModal();
  paint();
  localStorage.setItem(SEEN, "1");
}

export async function maybeOpenSetup() {
  if (localStorage.getItem(SEEN)) return;
  await refresh();
  if (!setupComplete(rows())) openSetup();
  else localStorage.setItem(SEEN, "1");
}

export async function renderOverview(fresh = true) {
  const box = byId("overview-cards");
  if (fresh) await refresh();
  const list = rows();
  const signature = JSON.stringify(list);
  if (!fresh && signature === overviewSignature) return;
  overviewSignature = signature;
  const by = Object.fromEntries(list.map((item) => [item.id, item]));
  box.replaceChildren(
    ...OVERVIEW_ORDER.map((id) => {
      const item = by[id];
      const info = OVERVIEW[id];
      const action = overviewAction(item);
      return statusCard({
        id,
        title: info.title,
        icon: info.icon,
        status: statusOf(item),
        line: item.status,
        primary: item.ok ? null : { label: action.label, primary: action.primary, run: () => runFix(id) },
        after: () => renderOverview(),
      });
    }),
  );
}

async function runFix(id) {
  if (id === "deck" && !settings().deckEnabled) return goToSetting("deck", '[data-setting="deckEnabled"]');
  if (id === "sgdb") return goToSetting("library", "#sgdb-key");
  if (id === "folder") return goToSetting("library", "#root");
  return FIXES[id]();
}

store.subscribe(() => {
  paint();
  if (byId("settings-dialog").open && !byId("overview-cards").closest("[hidden]")) renderOverview(false);
});
byId("setup-close").onclick = () => dialog.close();
byId("open-setup").onclick = () => openSetup();
window.addEventListener("focus", () => dialog.open && refresh().then(paint));
