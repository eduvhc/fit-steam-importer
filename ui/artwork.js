// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { toast } from "./activity.js";
import { goToSetting, settings } from "./settings.js";
import { invoke, byId } from "./common.js";

const dialog = byId("artwork-dialog");
const grid = byId("artwork-grid");
const keyOf = (game) => (game.app_id != null ? "app:" + game.app_id : game.target || game.folder);

const styles = {
  capsule: ["alternate", "blurred", "white_logo", "material", "no_logo"],
  wide: ["alternate", "blurred", "white_logo", "material", "no_logo"],
  hero: ["alternate", "blurred", "material"],
  logo: ["official", "white", "black", "custom"],
  icon: ["official", "custom"],
};
const sizes = {
  capsule: ["600x900", "342x482", "660x930"],
  wide: ["460x215", "920x430"],
  hero: ["1920x620", "3840x1240", "1600x650"],
  logo: [],
  icon: [],
};

let state = { game: null, kind: "capsule", source: "steam", hasKey: false, sgdbGame: null, chosen: null, request: 0 };

function options(select, values) {
  select.replaceChildren(new Option("Any", ""), ...values.map((value) => new Option(value.replace("_", " "), value)));
  select.disabled = !values.length;
}

function setStatus(text, tone = "") {
  const status = byId("artwork-status");
  status.textContent = text;
  status.dataset.tone = tone;
}

function filters() {
  const style = byId("sgdb-style").value;
  const size = byId("sgdb-size").value;
  return {
    styles: style ? [style] : [],
    dimensions: size ? [size] : [],
    animation: byId("sgdb-animation").value,
    nsfw: byId("sgdb-nsfw").checked,
    humor: byId("sgdb-humor").checked,
    epilepsy: byId("sgdb-epilepsy").checked,
    page: 0,
  };
}

function paintTabs() {
  for (const tab of dialog.querySelectorAll("[data-kind]")) tab.setAttribute("aria-selected", String(tab.dataset.kind === state.kind));
  for (const tab of dialog.querySelectorAll("[data-source]")) {
    tab.setAttribute("aria-selected", String(tab.dataset.source === state.source));
    if (tab.dataset.source === "steamgriddb") tab.hidden = !state.hasKey;
  }
  byId("artwork-filters").hidden = state.source !== "steamgriddb";
  byId("artwork-hint").hidden = state.hasKey;
  byId("artwork-position-row").hidden = state.kind !== "logo";
  grid.dataset.kind = state.kind;
  byId("artwork-current").dataset.kind = state.kind;
}

function media(candidate) {
  if (candidate.thumb.endsWith(".webm")) {
    const video = document.createElement("video");
    video.src = candidate.thumb;
    video.muted = true;
    video.loop = true;
    video.preload = "none";
    return video;
  }
  const img = document.createElement("img");
  img.loading = "lazy";
  img.decoding = "async";
  img.alt = "";
  img.src = candidate.thumb;
  return img;
}

function tile(candidate) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "art-option";
  button.setAttribute("role", "option");
  button.setAttribute("aria-selected", "false");
  const picture = media(candidate);
  const caption = document.createElement("span");
  caption.className = "art-caption";
  const dims = candidate.width ? candidate.width + "×" + candidate.height : "";
  caption.textContent = [candidate.style !== "official" && candidate.style, dims, candidate.author !== "Steam" && candidate.author].filter(Boolean).join(" · ") || candidate.label;
  button.title = candidate.label + (candidate.author ? " · by " + candidate.author : "");
  if (candidate.animated) {
    const badge = document.createElement("span");
    badge.className = "art-badge";
    badge.textContent = "Animated";
    button.append(badge);
  }
  button.append(picture, caption);
  picture.addEventListener("error", () => button.remove());
  if (picture instanceof HTMLImageElement)
    picture.addEventListener("load", () => {
      if (!candidate.width) caption.textContent = picture.naturalWidth + "×" + picture.naturalHeight + " · " + candidate.label.split(" · ").pop();
    });
  button.addEventListener("mouseenter", () => {
    if (picture instanceof HTMLVideoElement) picture.play().catch(() => {});
    else if (candidate.animated && candidate.url !== candidate.thumb) picture.src = candidate.url;
  });
  button.addEventListener("mouseleave", () => {
    if (picture instanceof HTMLVideoElement) picture.pause();
    else if (candidate.animated) picture.src = candidate.thumb;
  });
  button.onclick = () => {
    for (const other of grid.querySelectorAll("[aria-selected=true]")) other.setAttribute("aria-selected", "false");
    button.setAttribute("aria-selected", "true");
    state.chosen = candidate;
    byId("artwork-apply").disabled = false;
  };
  button.ondblclick = apply;
  return button;
}

function empty(text) {
  const note = document.createElement("p");
  note.className = "artwork-empty";
  note.textContent = text;
  return note;
}

async function load() {
  const request = ++state.request;
  state.chosen = null;
  byId("artwork-apply").disabled = true;
  paintTabs();
  grid.replaceChildren(empty("Loading artwork…"));
  try {
    const reply = await invoke("artwork_options", {
      key: keyOf(state.game),
      kind: state.kind,
      source: state.source,
      filters: state.source === "steamgriddb" ? filters() : null,
      sgdbGame: state.source === "steamgriddb" ? state.sgdbGame : null,
    });
    if (request !== state.request) return;
    if (state.source === "steamgriddb") state.sgdbGame = reply.sgdbGame;
    const current = byId("artwork-current");
    current.replaceChildren();
    if (reply.current) {
      const img = document.createElement("img");
      img.src = reply.current;
      img.alt = "Current custom artwork";
      current.append(img);
    } else {
      current.append(empty("Steam default"));
      if (state.retry) setTimeout(() => request === state.request && load(), 5000);
    }
    state.retry = false;
    byId("artwork-match").textContent = reply.matched ? "Matched: " + reply.matched : "";
    if (reply.position) byId("artwork-position").value = reply.position;
    grid.replaceChildren(
      ...(reply.candidates.length
        ? reply.candidates.map(tile)
        : [empty(state.source === "steam" ? "Steam has no public artwork of this type for this game." : "No SteamGridDB artwork matches these filters.")]),
    );
  } catch (error) {
    if (request === state.request) grid.replaceChildren(empty(String(error)));
  }
}

function restartNote(message) {
  byId("artwork-restart").hidden = !message.includes("restarts");
  setStatus(message || "Saved.", "good");
}

async function run(task, busyText) {
  setStatus(busyText);
  for (const button of dialog.querySelectorAll(".artwork-foot button")) button.disabled = true;
  try {
    const message = await task();
    state.retry = /restart/i.test(message || "");
    restartNote(message || "");
    await load();
  } catch (error) {
    setStatus(String(error), "bad");
  } finally {
    for (const button of dialog.querySelectorAll(".artwork-foot button")) button.disabled = false;
    byId("artwork-apply").disabled = !state.chosen;
  }
}

function apply() {
  const chosen = state.chosen;
  if (!chosen) return;
  run(
    () =>
      invoke("artwork_apply", {
        key: keyOf(state.game),
        kind: state.kind,
        url: chosen.url,
        from: (chosen.source === "steamgriddb" ? "SteamGridDB" : "Steam") + " · " + chosen.label + (chosen.author && chosen.author !== "Steam" ? " by " + chosen.author : ""),
      }),
    "Applying…",
  );
}

export async function openArtwork(game) {
  const info = await invoke("settings_integrations").catch(() => ({}));
  state = { ...state, game, hasKey: !!info.sgdbKey, sgdbGame: null, request: state.request };
  if (!state.hasKey) state.source = "steam";
  const defaults = settings();
  byId("sgdb-animation").value = defaults.sgdbStaticOnly ? "static" : "any";
  byId("sgdb-nsfw").checked = !!defaults.sgdbNsfw;
  byId("sgdb-humor").checked = !!defaults.sgdbHumor;
  byId("sgdb-epilepsy").checked = !!defaults.sgdbEpilepsy;
  byId("sgdb-search").value = "";
  byId("artwork-heading").textContent = game.name;
  byId("artwork-restart").hidden = true;
  setStatus(game.vibepollo && defaults.artworkToVibepollo ? "Capsules also update the Vibepollo cover." : "");
  fillFilters();
  if (!dialog.open) dialog.showModal();
  load();
}

function fillFilters() {
  const preferred = (settings().sgdbStyles || "").split(",").filter((style) => styles[state.kind].includes(style));
  options(byId("sgdb-style"), styles[state.kind]);
  byId("sgdb-style").value = preferred[0] || "";
  options(byId("sgdb-size"), sizes[state.kind]);
}

dialog.querySelector(".artwork-kinds").onclick = (event) => {
  const tab = event.target.closest("[data-kind]");
  if (!tab || tab.dataset.kind === state.kind) return;
  state.kind = tab.dataset.kind;
  fillFilters();
  load();
};
dialog.querySelector(".artwork-sources").onclick = (event) => {
  const tab = event.target.closest("[data-source]");
  if (!tab || tab.dataset.source === state.source) return;
  state.source = tab.dataset.source;
  load();
};
for (const id of ["sgdb-style", "sgdb-size", "sgdb-animation", "sgdb-nsfw", "sgdb-humor", "sgdb-epilepsy"]) byId(id).onchange = load;
let searchTimer;
byId("sgdb-search").oninput = () => {
  clearTimeout(searchTimer);
  searchTimer = setTimeout(async () => {
    const term = byId("sgdb-search").value.trim();
    if (!term) return;
    try {
      const found = await invoke("sgdb_search", { term });
      if (!found.length) return setStatus("SteamGridDB found nothing for " + term + ".", "bad");
      state.sgdbGame = found[0][0];
      setStatus("Showing " + found[0][1] + ".");
      load();
    } catch (error) {
      setStatus(String(error), "bad");
    }
  }, 450);
};
byId("close-artwork").onclick = () => dialog.close();
byId("artwork-connect").onclick = () => {
  dialog.close();
  goToSetting("library", "#sgdb-key");
};
byId("artwork-apply").onclick = apply;
byId("artwork-reset").onclick = () =>
  run(() => invoke("artwork_reset", { key: keyOf(state.game), kind: state.kind }), "Restoring Steam's artwork…");
byId("artwork-upload").onclick = async () => {
  const path = await invoke("plugin:dialog|open", {
    options: { title: "Choose artwork", directory: false, multiple: false, filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg"] }] },
  });
  if (!path) return;
  run(() => invoke("artwork_apply_file", { key: keyOf(state.game), kind: state.kind, path }), "Applying…");
};
byId("artwork-position").onchange = () =>
  run(() => invoke("artwork_set_logo_position", { key: keyOf(state.game), position: byId("artwork-position").value }).then(() => ""), "Saving…");
byId("artwork-restart").onclick = () =>
  invoke("steam_restart")
    .then(() => {
      byId("artwork-restart").hidden = true;
      toast("Steam is restarting.");
    })
    .catch((error) => toast(String(error), "bad"));
