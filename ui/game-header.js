// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { ACTIONS } from "./words.js";
import { runBulk, offered, preferred, setDeck, runManaged, removeChoices, openRemove } from "./game-menu.js";
import { settings } from "./settings.js";
import { toast } from "./activity.js";
import { glyph, attention } from "./status.js";
import { availability, primaryAction, stepActions, STEP_STATUS } from "./home-model.js";
import { openArtwork } from "./artwork.js";
import { copyView, size as sizeOf } from "./deck-copy-model.js";
import { invoke, byId, gameKey as key, confirmAction } from "./common.js";

let artworkKey;
let artworkRequest = 0;

function paintArtwork(source) {
  const img = byId("hero-image");
  if (source) {
    img.src = source;
    img.hidden = false;
    img.classList.remove("reveal");
    void img.offsetWidth;
    img.classList.add("reveal");
  } else {
    img.hidden = true;
    img.removeAttribute("src");
  }
}


export function renderHeader(game, chosen, busy) {
  const many = chosen.length > 1;
  byId("hero-label").textContent = many
    ? chosen.length + " games selected"
    : game
      ? game.app_id == null
        ? "Non-Steam game"
        : "Steam game"
      : "Library";
  byId("game-name").textContent = many ? chosen.map((item) => item.name).join(", ") : "";
  byId("featured").textContent = game?.name || "Your library";
  byId("featured").title = game?.name || "";
  byId("info-source").textContent = game ? (game.app_id == null ? "Games folder" : "Steam library") : "–";
  byId("availability").replaceChildren(...(game && !many ? availabilityRow(game) : []));
  byId("availability").closest(".availability-block").hidden = !game || many;
  const reason = game && !many ? attention(game) : null;
  renderCopy(many ? null : game);
  renderAttention(game, reason);
  renderLocation(game);
  const targets = many ? chosen : game ? [game] : [];
  const canAdd = !busy && offered(targets, true).length > 0;
  const action = !many && !busy ? primaryAction(game, { addTarget: canAdd ? preferred(targets, true) : null }) : null;
  const main = byId("add-main");
  main.hidden = many ? !canAdd : !action;
  main.dataset.tone = many ? "" : action?.tone || "";
  main.textContent = many ? mainLabel(targets, true) : action?.label || "";
  main.onclick = () => (many || action?.id === "add" ? runBulk(true, preferred(targets, true), targets) : runPrimary(action, game));
  const change = byId("change-artwork");
  change.hidden = !game || many || action?.id === "artwork" || (game.app_id == null && game.shortcut_id == null);
  change.onclick = () => openArtwork(game);
  const remove = byId("remove-open");
  remove.hidden = !targets.length || !removeChoices(targets, { deckEnabled: !!settings().deckEnabled, excluded: settings().deckExcludedGames || [], idle: !busy }).length;
  remove.onclick = () => openRemove(targets);
  const signature = game ? [key(game), game.shortcut_id, game.app_id, game.cover?.length].join("|") : "";
  if (signature === artworkKey) return;
  artworkKey = signature;
  loadArtwork(game, ++artworkRequest);
}

function mainLabel(targets, add) {
  const first = preferred(targets, add);
  if (!first) return add ? "Add" : "Remove";
  return ACTIONS[(add ? "add-" : "remove-") + first];
}

async function loadArtwork(game, request) {
  const logo = byId("game-logo");
  logo.hidden = true;
  logo.removeAttribute("src");
  byId("featured").classList.remove("sr");
  paintArtwork(game?.cover);
  if (game?.shortcut_id == null && game?.app_id == null) return;
  try {
    const art = await invoke("library_hero_art", {
      id: game.shortcut_id ?? null,
      appId: game.app_id ?? null,
    });
    if (request !== artworkRequest || !art) return;
    if (art.banner) paintArtwork(art.banner);
    if (art.logo) {
      logo.onload = () => {
        if (request !== artworkRequest) return;
        logo.hidden = false;
        byId("featured").classList.add("sr");
      };
      logo.src = art.logo;
    }
  } catch {}
}

const STEP_GLYPHS = { steam: "steam", vibepollo: "stream", deck: "deck" };
const openSteps = new Set();

function availabilityRow(game) {
  const deckEnabled = !!settings().deckEnabled;
  const excluded = (settings().deckExcludedGames || []).includes(key(game));
  return availability(game, { deckEnabled, excluded }).map((step) => {
    const item = document.createElement("li");
    item.className = "step-row";
    item.dataset.state = step.state;
    item.dataset.step = step.id;
    const status = STEP_STATUS[step.state];
    const head = document.createElement("button");
    head.type = "button";
    head.className = "step-head";
    const open = openSteps.has(step.id);
    head.setAttribute("aria-expanded", String(open));
    const mark = document.createElement("span");
    mark.className = "step-mark";
    mark.append(glyph(STEP_GLYPHS[step.id]));
    const text = document.createElement("span");
    text.className = "step-text";
    const name = document.createElement("strong");
    name.textContent = step.name;
    const detail = document.createElement("span");
    detail.textContent = step.detail;
    text.append(name, detail);
    const state = document.createElement("span");
    state.className = "step-state";
    const stateIcon = glyph(status.icon);
    stateIcon.setAttribute("aria-hidden", "true");
    const stateText = document.createElement("span");
    stateText.textContent = status.text;
    state.append(stateIcon, stateText);
    head.append(mark, text, state);
    head.onclick = () => {
      if (openSteps.has(step.id)) openSteps.delete(step.id);
      else openSteps.add(step.id);
      item.replaceWith(availabilityRow(game).find((row) => row.dataset.step === step.id));
    };
    item.append(head);
    if (step.toggle) item.append(deckToggle(game, step.toggle.on));
    if (open) item.append(stepPanel(step, game, deckEnabled));
    return item;
  });
}

function stepPanel(step, game, deckEnabled) {
  const panel = document.createElement("div");
  panel.className = "step-panel";
  const note = document.createElement("p");
  note.textContent = step.detail + ".";
  panel.append(note);
  for (const action of stepActions(step, game, { deckEnabled })) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = action.danger ? "secondary-button danger" : "secondary-button";
    button.textContent = action.label;
    button.onclick = () => runStepAction(action.id, game);
    panel.append(button);
  }
  return panel;
}

async function runStepAction(id, game) {
  try {
    if (id === "deck-settings") return (await import("./settings.js")).openLink("deck-settings");
    if (id === "deck-sync") {
      await invoke("deck_sync", { remove: false });
      return (await import("./deck-run.js")).openLastRun();
    }
    const [verb, target] = id.split("-");
    await runBulk(verb === "add", target, [game]);
  } catch (error) {
    toast(game.name + " · " + String(error), "bad");
  }
}

function deckToggle(game, on) {
  const button = document.createElement("button");
  button.className = "deck-toggle";
  button.type = "button";
  button.setAttribute("role", "switch");
  button.setAttribute("aria-checked", String(on));
  button.setAttribute("aria-label", "Sync to Steam Deck");
  button.title = on ? "Synced to the Steam Deck" : "Kept off the Steam Deck";
  const track = document.createElement("span");
  track.className = "switch";
  track.setAttribute("aria-hidden", "true");
  button.append(track);
  button.onclick = () => setDeckSync([game], !on);
  return button;
}

async function setDeckSync(games, include) {
  try {
    await setDeck(games, include);
  } catch (error) {
    toast(String(error), "bad");
  }
}

async function runPrimary(action, game) {
  if (!action) return;
  try {
    if (action.id === "fix-cover") {
      await invoke("vibepollo_fix_cover", { key: key(game) });
      toast("Fixing the cover of " + game.name + "…");
      return;
    }
    await runManaged(action.id, game);
  } catch (error) {
    toast(game.name + " · " + String(error), "bad");
  }
}

function renderCopy(game) {
  const box = byId("deck-copy");
  const view = copyView(game, { deckEnabled: !!settings().deckEnabled });
  box.hidden = !view;
  if (!view) return box.replaceChildren();
  box.dataset.state = view.state;
  const text = document.createElement("div");
  text.className = "deck-copy-text";
  const title = document.createElement("strong");
  title.textContent = view.title;
  const detail = document.createElement("span");
  detail.textContent = view.detail;
  text.append(title, detail);
  const actions = document.createElement("div");
  actions.className = "deck-copy-actions";
  for (const action of view.actions) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = action.danger ? "text-button danger" : "secondary-button";
    button.textContent = action.label;
    button.onclick = () => runCopy(action.id, game);
    actions.append(button);
  }
  const parts = [text, actions];
  if (view.progress != null) {
    const bar = document.createElement("progress");
    bar.className = "deck-copy-bar";
    bar.max = 1;
    bar.value = view.progress;
    bar.setAttribute("aria-label", view.title);
    parts.push(bar);
  }
  box.replaceChildren(...parts);
}

async function runCopy(id, game) {
  try {
    if (id === "send") await invoke("deck_copy_send", { key: key(game) });
    else if (id === "stop") await invoke("deck_cancel");
    else if (id === "verify") {
      toast("Checking every file of " + game.name + " on the Deck…");
      const damaged = await invoke("deck_copy_verify", { key: key(game) });
      toast(damaged ? damaged + " damaged file(s) found and sent again." : "Every file on the Deck matches the PC.", damaged ? "bad" : "good");
    }
    else if (id === "remove") {
      const size = game.deck_copy?.total ? " (" + sizeOf(game.deck_copy.total) + ")" : "";
      const sure = await confirmAction(
        "Remove " + game.name + " from the Deck?",
        "The copy on the Deck" + size + " and its shortcut are deleted, and Fit stops keeping it there. The game stays on your PC, and its streaming shortcut stays on the Deck. Sending it again copies everything once more.",
        "Remove from Deck",
      );
      if (!sure) return;
      toast("Removing " + game.name + " from the Deck…");
      await invoke("deck_copy_remove", { key: key(game) });
    }
  } catch (error) {
    toast(game.name + " · " + String(error), "bad");
  }
}

function renderAttention(game, reason) {
  const box = byId("game-attention");
  box.hidden = !reason;
  if (!reason) return box.replaceChildren();
  const text = document.createElement("span");
  text.textContent = reason;
  const icon = document.createElement("span");
  icon.className = "callout-icon";
  icon.setAttribute("aria-hidden", "true");
  box.replaceChildren(icon, text);
  const fix = game.cover_issue ? { id: "fix-cover", label: "Fix" } : game.app_id == null ? { id: "executable", label: "Choose executable" } : null;
  if (fix) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "callout-action";
    button.textContent = fix.label;
    button.onclick = () => runPrimary(fix, game);
    box.append(button);
  }
}

function renderLocation(game) {
  const cell = byId("hero-detail");
  const path = game?.target || game?.folder || "";
  if (!path) return cell.replaceChildren("–");
  const text = document.createElement("code");
  text.className = "location-path";
  text.textContent = path;
  text.title = path;
  const copy = document.createElement("button");
  copy.type = "button";
  copy.className = "link-button";
  copy.textContent = "Copy";
  copy.onclick = async () => {
    await navigator.clipboard.writeText(path);
    toast("Path copied.", "good");
  };
  const open = document.createElement("button");
  open.type = "button";
  open.className = "link-button";
  open.textContent = "Open folder";
  open.onclick = () => runManaged("explorer", game).catch((error) => toast(String(error), "bad"));
  cell.replaceChildren(text, copy, open);
}
