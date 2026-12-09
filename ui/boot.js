// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { initializeTitlebar } from "./titlebar.js";
import { renderLibrary, resumedPanel } from "./library.js";
import { toast } from "./activity.js";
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
  .then(() => startLive((state) => renderLibrary(state.games, state.busy, state.log, state.progress, state)))
  .then(() => (resumedPanel() ? openSettings(resumedPanel()) : maybeOpenSetup()))
  .then(() => checkOnStart())
  .catch((error) => {
    document.getElementById("status").textContent = "Could not open the importer.";
    document.getElementById("downloads-bar").dataset.alert = "true";
    document.getElementById("downloads-bar").hidden = false;
    toast(String(error), "bad");
  });
