// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { signInText, offers, SETUP_STEPS } from "./deck-setup-model.js";
import { invoke, byId } from "./common.js";
import { toast } from "./activity.js";

const dialog = byId("deck-setup-dialog");
let info = null;
let result = null;

async function settingsModule() {
  return import("./settings.js");
}

function show(id, visible) {
  byId(id).hidden = !visible;
}

function paint() {
  byId("deck-setup-how").textContent = signInText(info);
  const next = offers(info, result);
  show("deck-setup-trust", next.trustNewKey);
  show("deck-setup-key", next.useKey);
  show("deck-setup-forget", next.forgetPassword);
  show("deck-setup-agent", next.useAgent);
  const line = byId("deck-setup-result");
  line.textContent = result ? result.message : "";
  line.dataset.tone = result ? (result.ok ? "good" : "bad") : "";
  byId("deck-setup-host").textContent = info?.host || "";
}

async function refresh() {
  const [signIn, current] = await Promise.all([invoke("deck_sign_in"), settingsModule().then((module) => module.settings())]);
  info = { ...signIn, host: current.deckHost, user: current.deckUser };
  paint();
}

async function busy(button, work) {
  button.disabled = true;
  try {
    await work();
  } catch (error) {
    result = { ok: false, message: String(error) };
  } finally {
    button.disabled = false;
    await (await settingsModule()).loadSettings().catch(() => {});
    await refresh().catch(() => {});
  }
}

function renderSteps() {
  const list = byId("deck-setup-steps");
  list.replaceChildren(
    ...SETUP_STEPS.map((step) => {
      const item = document.createElement("li");
      const title = document.createElement("strong");
      title.textContent = step.title;
      const text = document.createElement("p");
      text.textContent = step.text;
      const code = document.createElement("code");
      code.textContent = step.code;
      item.append(title, text, code);
      if (step.link) {
        const link = document.createElement("button");
        link.type = "button";
        link.className = "link-button small";
        link.textContent = step.link.label;
        link.onclick = () => invoke("support_open_link", { url: step.link.url }).catch((error) => toast(String(error), "warn"));
        item.append(" ", link);
      }
      return item;
    }),
  );
}

export async function openDeckSetup() {
  result = null;
  renderSteps();
  byId("deck-setup-password").value = "";
  await refresh();
  if (!dialog.open) dialog.showModal();
}

byId("deck-setup-find").onclick = (event) =>
  busy(event.currentTarget, async () => {
    const found = await invoke("deck_find");
    if (!found) {
      result = { ok: false, message: "Fit did not find steamdeck.local. Make sure the Deck is awake and on the same network, or type its address in Deck address." };
      return;
    }
    await (await settingsModule()).updateSettings({ deckHost: found });
    result = { ok: true, message: "Found the Deck at " + found + "." };
  });

byId("deck-setup-save").onclick = (event) =>
  busy(event.currentTarget, async () => {
    const field = byId("deck-setup-password");
    if (!field.value) {
      result = { ok: false, message: "Enter the password you set with passwd on the Deck." };
      return;
    }
    await invoke("deck_save_password", { password: field.value });
    field.value = "";
    result = { ok: true, message: "Password saved in the system credential store." };
  });

byId("deck-setup-test").onclick = (event) =>
  busy(event.currentTarget, async () => {
    result = { ok: true, message: await invoke("deck_check") };
  });

byId("deck-setup-key").onclick = (event) =>
  busy(event.currentTarget, async () => {
    await invoke("deck_use_key");
    result = { ok: true, message: "Fit's key is installed on the Deck. Fit signs in with it from now on." };
  });

byId("deck-setup-trust").onclick = (event) =>
  busy(event.currentTarget, async () => {
    await invoke("deck_trust_host");
    result = { ok: true, message: "Fit forgot the old host key. Test the connection to trust the new one." };
  });

byId("deck-setup-forget").onclick = (event) =>
  busy(event.currentTarget, async () => {
    await invoke("deck_forget_password");
    result = { ok: true, message: "Password removed from the system credential store." };
  });

byId("deck-setup-agent").onclick = (event) =>
  busy(event.currentTarget, async () => {
    await invoke("deck_use_agent");
    result = { ok: true, message: "Fit signs in with a key from your SSH agent again." };
  });

byId("deck-setup-close").onclick = () => dialog.close();
byId("open-deck-setup")?.addEventListener("click", () => openDeckSetup().catch((error) => toast(String(error), "bad")));
