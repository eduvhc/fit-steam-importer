// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { runBulk, setDeck } from "../game-menu.js";
import { settings } from "../settings.js";
import { toast } from "../activity.js";
import { glyph } from "../status.js";
import { availability, stepActions, STEP_STATUS } from "../home-model.js";
import { invoke, gameKey as key } from "../common.js";

const STEP_GLYPHS = { steam: "steam", vibepollo: "stream", deck: "deck" };
const openSteps = new Set();

let selectedGame;
export function availabilityRow(game) {
  if (selectedGame !== key(game)) openSteps.clear();
  selectedGame = key(game);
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
      const replacement = availabilityRow(game).find((row) => row.dataset.step === step.id);
      item.replaceWith(replacement);
      replacement.querySelector(".step-head").focus({ preventScroll: true });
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
    if (id === "deck-settings") return (await import("../settings.js")).openLink("deck-settings");
    if (id === "deck-sync") {
      await invoke("deck_sync", { remove: false });
      return (await import("../deck-run.js")).openLastRun();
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
