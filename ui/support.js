// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
// Troubleshoot (a live checklist with one safe fix per problem) and Report a problem (redacted preview, nothing uploaded).
import { invoke, byId } from "./common.js";
import { FIX_LABELS, MARKS, summaryOf, reportContext, defaultTitle, cleanError } from "./support-model.js";
import { SSH_TOGGLE } from "./deck-setup-model.js";

const sheet = byId("troubleshoot-dialog");
const reportSheet = byId("report-dialog");
let checks = [];
let running = false;
let preview = null;
let lastError = "";

function say(text, tone = "neutral") {
  import("./activity.js").then(({ toast }) => toast(text, tone));
}

function row(check) {
  const line = document.createElement("li");
  line.className = "setup-row";
  line.dataset.state = check.state;
  line.dataset.id = check.id;
  const body = document.createElement("div");
  body.className = "setup-body";
  const title = document.createElement("strong");
  title.textContent = check.label;
  const status = document.createElement("span");
  status.className = "setup-status";
  status.textContent = check.detail;
  body.append(title, status);
  const mark = document.createElement("span");
  mark.className = "setup-mark";
  mark.textContent = MARKS[check.state] || "•";
  mark.setAttribute("aria-label", check.state);
  line.append(mark, body);
  const tools = document.createElement("div");
  tools.className = "support-tools";
  if (check.fix && (check.state === "fail" || check.state === "warn")) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = check.state === "fail" ? "play small" : "secondary-button small";
    button.textContent = FIX_LABELS[check.fix] || "Fix";
    button.onclick = () => fix(check);
    tools.append(button);
  }
  if (check.doc && check.state === "fail") {
    const help = document.createElement("button");
    help.type = "button";
    help.className = "link-button small";
    help.textContent = "Help";
    help.onclick = () => invoke("support_open_link", { url: check.doc }).catch((error) => say(cleanError(error), "warn"));
    tools.append(help);
  }
  if (check.id === "deck-ssh" && check.state === "fail") {
    const toggle = document.createElement("button");
    toggle.type = "button";
    toggle.className = "link-button small";
    toggle.textContent = "Get SSH Toggle for Decky";
    toggle.onclick = () => invoke("support_open_link", { url: SSH_TOGGLE }).catch((error) => say(cleanError(error), "warn"));
    tools.append(toggle);
  }
  if (tools.childNodes.length) line.append(tools);
  return line;
}

function paint() {
  byId("troubleshoot-steps").replaceChildren(...checks.map(row));
  byId("troubleshoot-summary").textContent = summaryOf(checks, running);
  byId("troubleshoot-summary").dataset.tone = running ? "neutral" : checks.some((check) => check.state === "fail") ? "bad" : checks.some((check) => check.state === "warn") ? "warn" : "good";
  byId("troubleshoot-again").disabled = running;
}

async function updates() {
  try {
    const found = await invoke("update_check");
    return found ? { state: "warn", detail: `Version ${found.version} is ready. Restart to update from the notification.` } : { state: "pass", detail: "Fit is up to date." };
  } catch {
    return { state: "warn", detail: "Could not check for updates. Fit tries again tomorrow.", fix: "retry" };
  }
}

async function runOne(item) {
  const index = checks.findIndex((check) => check.id === item.id);
  checks[index] = { ...checks[index], state: "running", detail: "Checking…", fix: null };
  paint();
  let result;
  try {
    result = item.id === "updates" ? { ...item, ...(await updates()) } : await invoke("troubleshoot_check", { id: item.id });
  } catch (error) {
    result = { ...item, state: "fail", detail: cleanError(error), fix: "retry" };
  }
  checks[index] = { label: item.label, ...result };
  paint();
}

async function runAll() {
  running = true;
  const items = await invoke("troubleshoot_items").catch(() => []);
  checks = items.map((item) => ({ ...item, state: "running", detail: "Waiting…" }));
  paint();
  for (const item of items) await runOne(item);
  running = false;
  paint();
}

async function fix(check) {
  try {
    if (check.fix === "deck-setup") return (await import("./deck-setup.js")).openDeckSetup();
    if (check.fix === "vibepollo-sign-in") await (await import("./account.js")).signIn();
    else if (!["retry", "redetect-steam"].includes(check.fix)) say(await invoke("troubleshoot_fix", { id: check.fix }), "good");
  } catch (error) {
    say(cleanError(error), "bad");
  }
  await runOne(check);
}

export async function openTroubleshoot() {
  if (!sheet.open) sheet.showModal();
  if (!running) await runAll();
}

function file(entry) {
  const box = document.createElement("details");
  const head = document.createElement("summary");
  head.textContent = `${entry.name} · ${Math.max(1, Math.round(entry.text.length / 1024))} KB`;
  const text = document.createElement("pre");
  text.className = "report-preview";
  text.textContent = entry.text;
  box.append(head, text);
  return box;
}

export async function openReport({ error = lastError, withChecks = false } = {}) {
  const context = reportContext({ error: error ? cleanError(error) : "", checks: withChecks ? checks.filter((check) => check.state !== "running") : [] });
  byId("report-title").value = defaultTitle(error);
  byId("report-what").value = "";
  byId("report-summary").textContent = "Collecting…";
  byId("report-files").replaceChildren();
  if (!reportSheet.open) reportSheet.showModal();
  byId("report-what").focus();
  try {
    preview = { context, ...(await invoke("report_preview", { context })) };
    byId("report-summary").textContent = preview.summary;
    byId("report-files").replaceChildren(...preview.files.map(file));
  } catch (failure) {
    preview = null;
    byId("report-summary").textContent = "Fit could not collect the details: " + cleanError(failure);
  }
}

export function rememberError(error) {
  lastError = String(error ?? "");
}

byId("open-troubleshoot").onclick = () => openTroubleshoot();
byId("open-report").onclick = () => openReport({ error: "" });
byId("troubleshoot-again").onclick = () => runAll();
byId("troubleshoot-close").onclick = () => sheet.close();
byId("troubleshoot-report").onclick = () => openReport({ error: "", withChecks: true });
byId("report-close").onclick = () => reportSheet.close();
byId("report-save").onclick = async () => {
  try {
    const name = await invoke("report_save", { context: preview?.context || "" });
    say(`Saved ${name} in Downloads. Attach it to the issue.`, "good");
  } catch (error) {
    say(cleanError(error), "bad");
  }
};
byId("report-open").onclick = async () => {
  const title = byId("report-title").value.trim() || "Problem report";
  try {
    await invoke("report_open", { title, description: byId("report-what").value.trim(), summary: preview?.summary || "" });
    say("Opened GitHub in your browser. Check the issue, then submit it there.", "good");
  } catch (error) {
    say(cleanError(error), "bad");
  }
};

// Live: rows re-check themselves when what they depend on changes, while the sheet is open.
const LIVE = { deckOnline: ["deck-found", "deck-ssh", "deck-sign-in", "deck-space", "deck-steam"], steamRunning: ["steam"], vibepolloUp: ["vibepollo"], networkOnline: ["network"] };
import("./live.js").then(({ store }) => {
  let before = store.get();
  store.subscribe((state) => {
    const ids = Object.entries(LIVE).filter(([field]) => before[field] != null && state[field] != null && before[field] !== state[field]).flatMap(([, list]) => list);
    before = state;
    if (!sheet.open || running || !ids.length) return;
    for (const check of checks.filter((item) => ids.includes(item.id))) runOne(check);
  });
});
