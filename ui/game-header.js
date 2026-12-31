// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { ACTIONS } from "./words.js";
import { runBulk, offered, preferred, runManaged, removeChoices, openRemove } from "./game-menu.js";
import { settings } from "./settings.js";
import { toast } from "./activity.js";
import { attention } from "./status.js";
import { primaryAction } from "./home-model.js";
import { openArtwork } from "./artwork.js";
import { renderCopy } from "./deck-copy.js";
import { renderLocation } from "./game/files.js";
import { showSections } from "./game/sections.js";
import { availabilityRow } from "./game/connections.js";
import { setScene } from "./library/cover.js";
import { invoke, byId, gameKey as key } from "./common.js";

let artworkKey;
let artworkRequest = 0;

function paintArtwork(source) {
  const img = byId("hero-image");
  if (source) {
    img.onerror = () => { img.hidden = true; };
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
  showSections(game && !many ? key(game) : "");
  const reason = game && !many ? attention(game) : null;
  renderCopy(many ? null : game);
  renderLocation(game);
  const targets = many ? chosen : game ? [game] : [];
  const canAdd = !busy && offered(targets, true).length > 0;
  const action = !many && !busy ? primaryAction(game, { addTarget: canAdd ? preferred(targets, true) : null }) : null;
  renderAttention(game, reason, action?.id);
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
  setScene(byId("hero-image").parentElement, game?.name || "");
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

function renderAttention(game, reason, primary) {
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
  if (fix && fix.id !== primary) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "callout-action";
    button.textContent = fix.label;
    button.onclick = () => runPrimary(fix, game);
    box.append(button);
  }
}
