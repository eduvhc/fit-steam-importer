// The status cards in Settings (Vibepollo, Steam Deck, SteamGridDB) and the Steam and Vibepollo facts.
import { toast } from "./activity.js";
import { statusCard } from "./status-card.js";
import { STATUS } from "./settings-model.js";
import { relativeTime } from "./activity-model.js";
import { signIn, signOut } from "./account.js";
import { openLastRun } from "./deck-run.js";
import { invoke, byId } from "./common.js";
import { settings, goToSetting, updateSettings } from "./settings.js";
import { sshTip, SSH_TOGGLE } from "./deck-setup-model.js";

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

/** @param {HTMLElement} target @param {[string, string][]} facts */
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

/** @type {Record<string, () => unknown>} */
const CARD_RUN = {
  "deck-test": () => invoke("deck_test"),
  "deck-last": () => openLastRun(),
  "vibepollo-sign-out": () => signOut(),
  "sgdb-remove": () => invoke("sgdb_remove_key").then(() => "SteamGridDB key removed."),
};

/** @param {string} id */
export async function runCardAction(id) {
  const reply = await CARD_RUN[id]?.();
  if (typeof reply === "string") toast(reply);
  if (byId("settings-dialog")?.open) renderCards();
}

/** @param {boolean | null | undefined} online */
export function renderSshTip(online) {
  const card = byId("deck-card").querySelector(".status-card");
  const tip = sshTip(settings(), online);
  card?.querySelector(".ssh-tip")?.remove();
  if (!tip || !card) return;
  const box = document.createElement("div");
  box.id = "ssh-tip";
  box.className = "card-footer ssh-tip";
  box.setAttribute("role", "note");
  box.dataset.tone = tip.urgent ? "warn" : "info";
  const icon = document.createElement("span");
  icon.className = "callout-icon";
  icon.setAttribute("aria-hidden", "true");
  const text = document.createElement("span");
  text.textContent = tip.text;
  const get = document.createElement("button");
  get.type = "button";
  get.className = "callout-action";
  get.textContent = "Get it";
  get.onclick = () => invoke("support_open_link", { url: SSH_TOGGLE }).catch((error) => toast(String(error), "warn"));
  const close = document.createElement("button");
  close.type = "button";
  close.className = "callout-dismiss";
  close.id = "ssh-tip-dismiss";
  close.setAttribute("aria-label", "Don't show this tip again");
  close.title = "Don't show again";
  close.textContent = "×";
  close.onclick = () => {
    box.remove();
    updateSettings({ sshTipDismissed: true }).catch((error) => toast(String(error), "warn"));
  };
  box.replaceChildren(icon, text, get, close);
  card.append(box);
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
  const deckStatus = !settings().deckEnabled ? STATUS.off : online === true ? STATUS.good : STATUS.warn;
  const where = (settings().deckUser || "deck") + "@" + (settings().deckHost || "–");
  byId("deck-card").replaceChildren(
    statusCard({
      id: "deck",
      title: "Steam Deck",
      icon: "deck",
      status: deckStatus,
      line: !settings().deckEnabled
        ? "Off · turn it on below."
        : (online === true ? "Online at " + where : online === false ? "Not reachable at " + where : "Checking " + where + "…"),
      primary: settings().deckEnabled
        ? { label: "Sync now", run: () => invoke("deck_sync", { remove: false }).then(() => "Updating the Deck with your streaming games…") }
        : { label: "Connect", run: () => goToSetting("deck", '[data-setting="deckEnabled"]') },
      links: settings().deckEnabled ? [["Test connection", () => invoke("deck_test")], ["Last sync", () => openLastRun()]] : [],
      after: refresh,
    }),
  );
  renderSshTip(online);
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
  factList(byId("vibepollo-details"), [["Web UI address", info.vibepolloUrl || "–"], ["Password stored in", "the system credential store"]]);
  factList(
    byId("steam-details"),
    info.steam
      ? [["Steam install folder", info.steam.path], ["Signed-in Steam account", info.steam.account], ["Shortcut file", info.steam.shortcuts]]
      : [["Steam", info.steamError || "Steam was not found."]],
  );
}

export const renderIntegrations = renderCards;

