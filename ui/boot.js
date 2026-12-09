import { initializeTitlebar } from "./titlebar.js";
import { renderLibrary, resumedPanel } from "./library.js";
import { toast } from "./activity.js";
import { byId } from "./common.js";
import { loadSettings, openSettings } from "./settings.js";
import { startLive } from "./live.js";
import "./drop.js";
import { maybeOpenSetup } from "./setup.js";
import "./palette.js";
import "./search.js";
import "./deck-setup.js";
import "./support.js";
import { checkOnStart } from "./updates.js";

initializeTitlebar();
loadSettings()
  .catch((error) => toast(String(error), "bad"))
  .then(() => startLive((/** @type {import("./store.js").State} */ state) => renderLibrary(state.games, state.busy, state.log, state.progress)))
  .then(() => (resumedPanel() ? openSettings(resumedPanel()) : maybeOpenSetup()))
  .then(() => checkOnStart())
  .catch((error) => {
    byId("status").textContent = "Could not open the importer.";
    byId("downloads-bar").dataset.alert = "true";
    byId("downloads-bar").hidden = false;
    toast(String(error), "bad");
  });
