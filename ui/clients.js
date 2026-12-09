// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { toast } from "./activity.js";
import { iconTile, deviceIcon } from "./icons.js";
import { GROUPS, has, toggle, validMode, sortClients, rowView, sheetView, ACCESS_CHOICES } from "./clients-model.js";
import { invoke, byId } from "./common.js";

let sheetUuid = null;
const sheet = byId("client-dialog");
let clients = [];
let loading = false;

const element = (tag, className, text) => {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text != null) node.textContent = text;
  return node;
};

async function change(command, args, message) {
  try {
    clients = await invoke(command, args);
    if (message) toast(message);
  } catch (error) {
    toast(String(error), "bad");
  }
  render();
}

function switchRow(name, note, checked, onChange) {
  const row = element("label", "setting toggle-row client-toggle");
  const text = element("span");
  text.append(element("span", "setting-name", name), element("span", "setting-note", note));
  const input = element("input");
  input.type = "checkbox";
  input.setAttribute("role", "switch");
  input.checked = checked;
  input.onchange = () => onChange(input.checked);
  const knob = element("span", "switch");
  knob.setAttribute("aria-hidden", "true");
  row.append(text, input, knob);
  return row;
}

function confirmUnpair(client) {
  const dialog = byId("confirm-dialog");
  const accept = byId("confirm-accept");
  byId("confirm-heading").textContent = "Unpair " + client.name + "?";
  byId("confirm-copy").textContent =
    "The device can no longer stream from this PC until it is paired again in Moonlight with a new PIN.";
  byId("confirm-list").replaceChildren();
  accept.textContent = "Unpair";
  byId("confirm-list").hidden = true;
  dialog.returnValue = "";
  const closed = new Promise((resolve) => dialog.addEventListener("close", resolve, { once: true }));
  dialog.showModal();
  accept.focus();
  return closed.then(() => {
    accept.textContent = "Remove";
    byId("confirm-list").hidden = false;
    return dialog.returnValue === "accept";
  });
}

function details(client) {
  const body = element("div", "client-details");
  for (const group of GROUPS) {
    body.append(element("h5", "client-group", group.title));
    for (const [bit, name, note] of group.items)
      body.append(
        switchRow(name, note, has(client.perm, bit), (on) =>
          change("clients_update", { change: { uuid: client.uuid, perm: toggle(client.perm, bit, on) } }),
        ),
      );
  }
  body.append(
    switchRow(
      "Allow client commands",
      "Runs this device's Vibepollo commands when it connects.",
      client.allowClientCommands,
      (on) => change("clients_update", { change: { uuid: client.uuid, allowClientCommands: on } }),
    ),
  );
  return body;
}

function display(client) {
  const body = element("div", "client-details");
  const mode = element("label", "setting stacked");
  const modeText = element("span");
  modeText.append(
    element("span", "setting-name", "Screen mode for this device"),
    element("span", "setting-note", "Such as 1920x1080x60. Empty uses the device's own."),
  );
  const modeInput = element("input");
  modeInput.value = client.displayMode;
  modeInput.placeholder = "Device's own";
  modeInput.setAttribute("aria-label", "Screen mode for this device");
  modeInput.spellcheck = false;
  modeInput.onchange = () => {
    if (!validMode(modeInput.value)) {
      toast("Display mode must look like 1920x1080x60.", "warn");
      modeInput.value = client.displayMode;
      return;
    }
    change("clients_update", { change: { uuid: client.uuid, displayMode: modeInput.value.trim() } });
  };
  mode.append(modeText, modeInput);
  body.append(mode);
  return body;
}

function row(client) {
  const view = rowView(client);
  const item = element("button", "client-row");
  item.type = "button";
  item.dataset.uuid = client.uuid;
  item.title = "Manage " + view.name;
  const icon = iconTile(deviceIcon(client));
  const text = element("span", "client-text");
  text.append(element("span", "client-name", view.name), element("span", "client-seen", view.status));
  text.lastChild.dataset.online = String(view.online);
  const chip = element("span", "state-chip client-access", view.access);
  chip.dataset.tone = view.access === "Custom" ? "warn" : "off";
  const chevron = element("span", "client-chevron", "›");
  chevron.setAttribute("aria-hidden", "true");
  item.append(icon, text, chip, chevron);
  item.onclick = () => openSheet(client.uuid);
  return item;
}

function radioCard(client, choice, current) {
  const label = element("label", "access-card");
  const input = element("input");
  input.type = "radio";
  input.name = "client-access";
  input.value = choice.id;
  input.checked = current === choice.id;
  input.onchange = () => change("clients_preset", { uuid: client.uuid, preset: choice.id }, client.name + ": " + choice.label + ".");
  const text = element("span");
  text.append(element("span", "setting-name", choice.label + (choice.id === "streaming" ? " (recommended)" : "")), element("span", "setting-note", choice.note));
  label.append(input, text);
  return label;
}

function paintSheet() {
  const client = clients.find((item) => item.uuid === sheetUuid);
  if (!client) {
    if (sheet.open) sheet.close();
    return;
  }
  const view = sheetView(client);
  const open = (selector, fallback) => sheet.querySelector(selector)?.open ?? fallback;
  const head = element("header", "client-sheet-head");
  const close = element("button", "icon-button small", "×");
  close.type = "button";
  close.autofocus = true;
  close.setAttribute("aria-label", "Close");
  close.onclick = () => sheet.close();
  const title = element("h2", "", view.name);
  title.id = "client-sheet-title";
  head.append(iconTile(deviceIcon(client)), title, close);
  const access = element("fieldset", "access-cards sheet-section");
  access.append(element("legend", "", "Access"), ...ACCESS_CHOICES.map((choice) => radioCard(client, choice, view.access)));
  const customize = element("details", "advanced-section sheet-section client-customize");
  customize.open = open(".client-customize", view.customizeOpen);
  customize.append(element("summary", "", view.access === "custom" ? "Customize · custom permissions" : "Customize"), details(client));
  const screen = element("details", "advanced-section sheet-section client-display");
  screen.open = open(".client-display", false);
  screen.append(element("summary", "", "Display"), display(client));
  const device = element("section", "sheet-section client-device");
  device.append(element("h3", "", "Device"));
  const nameRow = element("label", "setting stacked");
  const name = element("input", "client-sheet-name");
  name.value = view.name;
  name.maxLength = 64;
  name.spellcheck = false;
  name.onchange = () => {
    const next = name.value.trim();
    if (!next) {
      toast("A device needs a name.", "warn");
      name.value = view.name;
      return;
    }
    if (next !== client.name) change("clients_update", { change: { uuid: client.uuid, name: next } }, "Renamed to " + next + ".");
  };
  name.onkeydown = (event) => {
    if (event.key === "Enter") name.blur();
  };
  nameRow.append(element("span", "setting-name", "Name"), name);
  const unpair = element("button", "text-danger", "Unpair this device");
  unpair.type = "button";
  unpair.onclick = async () => {
    if (await confirmUnpair(client)) {
      await change("clients_unpair", { uuid: client.uuid }, client.name + " was unpaired.");
      sheet.close();
    }
  };
  device.append(nameRow, unpair);
  sheet.replaceChildren(head, access, customize, screen, device);

}

function openSheet(uuid) {
  sheetUuid = uuid;
  paintSheet();
  if (!sheet.open) sheet.showModal();
}

sheet.addEventListener("close", () => {
  const uuid = sheetUuid;
  sheetUuid = null;
  byId("clients-list").querySelector?.('.client-row[data-uuid="' + uuid + '"]')?.focus?.();
});

function render() {
  const list = byId("clients-list");
  if (!list) return;
  if (!clients.length) {
    list.replaceChildren(element("p", "panel-note", loading ? "Loading clients…" : "No devices are paired with Vibepollo."));
    return;
  }
  list.replaceChildren(...sortClients(clients).map(row));
  if (sheetUuid && sheet.open) paintSheet();
}

export async function renderClients() {
  loading = true;
  render();
  try {
    clients = await invoke("clients_list");
  } catch (error) {
    clients = [];
    loading = false;
    byId("clients-list").replaceChildren(element("p", "panel-note", String(error)));
    return;
  }
  loading = false;
  render();
}
