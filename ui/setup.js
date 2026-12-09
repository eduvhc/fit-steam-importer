import { checklist, OVERVIEW, OVERVIEW_ORDER, overviewAction, setupComplete } from "./setup-model.js";
import { statusOf } from "./settings-model.js";
import { statusCard } from "./status-card.js";
import { invoke, byId } from "./common.js";
import { settings, goToSetting } from "./settings.js";
import { store } from "./live.js";
import { toast } from "./activity.js";

// The Settings overview cards. The first-run check is the troubleshooter.
const SEEN = "setupChecklistSeen";
/** @type {Partial<import("./bindings").Integrations>} */
let integrations = {};
/** @type {string | null} */
let folderKind = null;
let overviewSignature = "";

async function refresh() {
  const [info, folder] = await Promise.all([
    invoke("settings_integrations").catch(() => ({})),
    settings().gamesFolder ? invoke("library_inspect_drop", { path: settings().gamesFolder }).catch(() => null) : null,
  ]);
  integrations = info || {};
  folderKind = folder?.kind || null;
}

function rows() {
  const state = store.get();
  return checklist({ integrations, settings: settings(), deckOnline: state.deckOnline, folderKind, games: state.games.length });
}

/** @type {Record<string, () => unknown>} */
const FIXES = {
  steam: async () => {
    await refresh();
    if (!integrations.steam) toast("Install Steam or sign in to it, then check again.", "warn");
  },
  vibepollo: async () => (await import("./account.js")).signIn(),
  deck: () => (settings().deckEnabled && settings().deckHost ? invoke("deck_test") : goToSetting("deck", '[data-setting="deckEnabled"]')),
  sgdb: () => goToSetting("library", "#sgdb-key"),
  folder: () => goToSetting("library", "#root"),
};

export async function maybeOpenSetup() {
  if (localStorage.getItem(SEEN)) return;
  localStorage.setItem(SEEN, "1");
  await refresh();
  if (!setupComplete(rows())) (await import("./support.js")).openTroubleshoot();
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
        primary: item.ok || !action ? null : { label: action.label, primary: action.primary, run: () => FIXES[id]() },
        after: () => renderOverview(),
      });
    }),
  );
}

store.subscribe(() => {
  if (byId("settings-dialog").open && !byId("overview-cards").closest("[hidden]")) renderOverview(false);
});
