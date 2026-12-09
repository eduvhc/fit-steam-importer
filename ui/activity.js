// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
import { invoke, byId, gameKey } from "./common.js";
import { iconTile } from "./icons.js";
import { cleanError } from "./support-model.js";
import { AREAS, areaOf, tileFor, freshEntries, toastLifetime, TOAST_LIMIT, TOAST_FRESH_SECONDS, toneOf, titleOf, groupByDay, drawerEntries, unseenProblems, GAME_HISTORY, relativeTime, exactTime, actionsFor, createGate, entryKey } from "./activity-model.js";

let seen = null;
let showAll = false;
let lastPage = null;
const SEEN = "eventsSeen";

const glyphs = { good: "✓", bad: "✕", warn: "!", neutral: "•" };

function tile(entry, covers) {
  const choice = tileFor(entry, covers);
  if (choice.kind === "cover") {
    const art = document.createElement("img");
    art.className = "entry-tile";
    art.src = choice.src;
    art.alt = "";
    return art;
  }
  const art = iconTile(choice.area, AREAS[choice.area].label);
  art.classList.add("entry-tile");
  art.dataset.area = choice.area;
  return art;
}

async function runAction(id, entry) {
  try {
    if (id === "open-game") {
      closeDrawer();
      return (await import("./library.js")).openGame(entry.game);
    }
    if (id === "view-steps") {
      closeDrawer();
      return (await import("./deck-run.js")).openLastRun();
    }
    if (id === "retry-deck") return await invoke("deck_sync", { remove: false });
    if (id === "retry-vibepollo") {
      await invoke("vibepollo_force_sync");
      toast("Vibepollo is syncing the Steam library.");
    }
  } catch (error) {
    toast(String(error), "bad");
  }
}

export function entryRow(entry, covers, now = new Date(), actions = true) {
  const tone = toneOf(entry);
  const item = document.createElement("li");
  item.className = "entry";
  item.dataset.tone = tone;
  item.dataset.area = areaOf(entry);
  const body = document.createElement("div");
  body.className = "entry-body";
  const head = document.createElement("div");
  head.className = "entry-head";
  const title = document.createElement("strong");
  title.textContent = titleOf(entry);
  const time = document.createElement("time");
  time.dateTime = new Date(entry.time * 1000).toISOString();
  time.textContent = relativeTime(entry.time, now);
  time.title = exactTime(entry.time);
  head.append(title, time);
  body.append(head);
  const tools = document.createElement("div");
  tools.className = "entry-tools";
  if (entry.detail) {
    const detail = document.createElement("details");
    const summary = document.createElement("summary");
    summary.textContent = "Details";
    const text = document.createElement("pre");
    text.textContent = entry.detail;
    detail.append(summary, text);
    tools.append(detail);
  }
  for (const action of actions ? actionsFor(entry) : []) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "entry-action";
    button.textContent = action.label;
    button.onclick = (event) => {
      event.stopPropagation();
      runAction(action.id, entry);
    };
    tools.append(button);
  }
  if (tools.childNodes.length) body.append(tools);
  const mark = document.createElement("span");
  mark.className = "entry-mark";
  mark.textContent = glyphs[tone];
  mark.setAttribute("aria-hidden", "true");
  item.append(tile(entry, covers), body, mark);
  return item;
}

function groups(entries, covers, className, actions) {
  const now = new Date();
  return groupByDay(entries, now).flatMap(({ label, entries }) => {
    const heading = document.createElement("li");
    heading.className = className;
    heading.textContent = label;
    return [heading, ...entries.map((entry) => entryRow(entry, covers, now, actions))];
  });
}

export function renderActivity(entries, game, games) {
  const covers = new Map(
    games.filter((item) => item.cover).map((item) => [gameKey(item), item.cover]),
  );
  const key = game ? gameKey(game) : null;
  const relevant = key ? entries.filter((entry) => entry.game === key).slice(-GAME_HISTORY) : [];
  const list = byId("activity");
  list.replaceChildren(...groups(relevant, covers, "event-group", false));
  if (!relevant.length) {
    const empty = document.createElement("li");
    empty.className = "event-empty";
    empty.textContent = "Nothing has happened to this game yet.";
    list.append(empty);
  }
  toastNew(entries);
}

const shown = new Set();
const gate = createGate();

function toastNew(entries) {
  const newest = entries.length ? entries[entries.length - 1].time : 0;
  if (seen === null) for (const entry of entries) shown.add(entryKey(entry));
  for (const entry of freshEntries(entries, seen, Date.now() / 1000, shown)) {
    shown.add(entryKey(entry));
    toast(entryToast(entry), toneOf(entry), [entry.kind, entry.game, entry.message].join("|"));
  }
  seen = Math.max(seen ?? 0, newest, Math.floor(Date.now() / 1000) - TOAST_FRESH_SECONDS);
}

function entryToast(entry) {
  const item = document.createElement("div");
  item.dataset.tone = toneOf(entry);
  const choice = areaOf(entry);
  const tile = iconTile(choice, AREAS[choice].label);
  tile.classList.add("toast-icon");
  const text = document.createElement("span");
  text.className = "toast-text";
  text.textContent = titleOf(entry);
  text.title = titleOf(entry);
  const details = document.createElement("button");
  details.type = "button";
  details.className = "toast-details";
  details.textContent = "Details";
  details.onclick = async () => {
    for (const dialog of document.querySelectorAll("dialog[open]")) dialog.close();
    openDrawer();
  };
  item.append(tile, text, details);
  return item;
}

function raiseToasts() {
  const stack = byId("toasts");
  if (!stack.showPopover) return;
  const modals = [...document.querySelectorAll("dialog[open]")].filter((dialog) => dialog.matches(":modal"));
  const home = modals.at(-1) || document.body;
  if (stack.parentElement !== home) home.append(stack);
  if (stack.matches(":popover-open")) stack.hidePopover();
  if (stack.children.length) stack.showPopover();
}

if (typeof MutationObserver === "function") new MutationObserver(() => {
  const stack = byId("toasts");
  if (!stack.children.length && stack.matches?.(":popover-open")) stack.hidePopover();
}).observe(byId("toasts"), { childList: true });
document.addEventListener("close", (event) => {
  if (event.target?.tagName === "DIALOG") raiseToasts();
}, true);
document.addEventListener("toggle", (event) => {
  if (event.target?.tagName === "DIALOG" && event.newState === "open") raiseToasts();
}, true);

function schedule(item) {
  clearTimeout(item.timer);
  const life = Number(item.dataset.life) || toastLifetime(item.dataset.tone);
  if (life) item.timer = setTimeout(() => item.remove(), life);
}

/** @param {string | HTMLElement} content @param {string} [tone] @param {string | null} [key] */
export function toast(content, tone = "neutral", key = null) {
  const stack = byId("toasts");
  key ??= typeof content === "string" ? `${tone}|${content}` : content.textContent;
  const same = [...stack.children].find((item) => item.dataset.key === key);
  if (same) {
    const count = Number(same.dataset.count || 1) + 1;
    same.dataset.count = count;
    same.querySelector(".toast-count").textContent = `×${count}`;
    clearTimeout(same.timer);
    schedule(same);
    stack.append(same);
    raiseToasts();
    gate(key);
    return;
  }
  if (typeof content === "string" && gate(key) === "repeat") return;
  const item = document.createElement("div");
  item.dataset.key = key;
  item.className = "toast";
  if (typeof content === "string") {
    item.dataset.tone = tone;
    const text = document.createElement("span");
    text.className = "toast-text";
    text.textContent = tone === "bad" ? cleanError(content) : content;
    item.append(text);
    if (tone === "bad") {
      console.warn(content);
      for (const [label, open] of [
        ["Troubleshoot", (support) => support.openTroubleshoot()],
        ["Report problem", (support) => support.openReport({ error: content })],
      ]) {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "toast-undo toast-quiet";
        button.textContent = label;
        button.onclick = () => import("./support.js").then(open);
        item.append(button);
      }
    }
  } else {
    item.dataset.tone = content.dataset.tone;
    if (content.dataset.life) item.dataset.life = content.dataset.life;
    item.append(...content.childNodes);
  }
  const close = document.createElement("button");
  close.className = "toast-close";
  close.setAttribute("aria-label", "Dismiss");
  close.textContent = "×";
  close.onclick = () => item.remove();
  const count = document.createElement("span");
  count.className = "toast-count";
  item.append(count, close);
  stack.append(item);
  while (stack.children.length > TOAST_LIMIT) stack.firstElementChild.remove();
  raiseToasts();
  schedule(item);
}

export function renderDrawer(entries, progress, games, busy) {
  const covers = new Map(games.filter((item) => item.cover).map((item) => [gameKey(item), item.cover]));
  const game = progress?.game ? games.find((item) => gameKey(item) === progress.game) : null;
  renderBar(progress, game, busy);
  const current = byId("current");
  current.hidden = !busy;
  if (busy) {
    const row = document.createElement("div");
    row.className = "current-row";
    const body = document.createElement("div");
    body.className = "current-body";
    const title = document.createElement("strong");
    title.textContent = game?.name || progress?.label || "Scanning the library";
    const detail = document.createElement("span");
    detail.className = "current-detail";
    detail.textContent = progress?.label && game ? progress.label : "Reading the games folder, Steam and Vibepollo";
    const meter = document.createElement("div");
    meter.className = "meter" + (progress?.total ? "" : " indeterminate");
    const fill = document.createElement("span");
    fill.style.width = progress?.total ? Math.round((100 * progress.done) / progress.total) + "%" : "";
    meter.append(fill);
    body.append(title, detail, meter);
    row.append(iconTile("sync", "In progress"), body);
    current.replaceChildren(row);
  } else current.replaceChildren();
  const fresh = lastPage?.entries !== entries;
  lastPage = { entries, covers };
  byId("events-dot").hidden = !unseenProblems(entries, Number(localStorage.getItem(SEEN)) || 0);
  if (fresh && !byId("events-drawer").hidden) renderEntries();
}

function renderEntries() {
  if (!lastPage) return;
  const list = byId("activity-list");
  const shownEntries = drawerEntries(lastPage.entries, { all: showAll });
  const now = new Date();
  list.replaceChildren(...shownEntries.map((entry) => entryRow(entry, lastPage.covers, now, true)));
  if (!shownEntries.length) {
    const item = document.createElement("li");
    item.className = "downloads-empty";
    item.textContent = "Nothing has happened yet.";
    list.append(item);
  }
  byId("events-all").setAttribute("aria-pressed", String(showAll));
  byId("events-all").textContent = showAll ? "Recent only" : "Show all";
}

export function openDrawer() {
  const drawer = byId("events-drawer");
  drawer.hidden = false;
  byId("open-events").setAttribute("aria-expanded", "true");
  renderEntries();
  const newest = lastPage?.entries.at(-1)?.time || Math.floor(Date.now() / 1000);
  localStorage.setItem(SEEN, String(newest));
  byId("events-dot").hidden = true;
  byId("close-events").focus();
}

export function closeDrawer() {
  const drawer = byId("events-drawer");
  if (drawer.hidden) return;
  drawer.hidden = true;
  byId("open-events").setAttribute("aria-expanded", "false");
  byId("open-events").focus();
}

byId("open-events").onclick = () => (byId("events-drawer").hidden ? openDrawer() : closeDrawer());
byId("open-activity").onclick = () => openDrawer();
byId("close-events").onclick = () => closeDrawer();
byId("events-all").onclick = () => {
  showAll = !showAll;
  renderEntries();
};
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !byId("events-drawer").hidden && !document.querySelector("dialog[open]")) {
    event.preventDefault();
    event.stopImmediatePropagation();
    closeDrawer();
  }
}, true);

function renderBar(progress, game, busy) {
  const bar = byId("downloads-bar");
  bar.classList.toggle("active", busy);
  bar.hidden = !busy && !bar.dataset.alert;
  byId("bar-detail").textContent = busy && progress ? (game ? game.name + " · " : "") + progress.label : "";
  byId("bar-progress").hidden = !(busy && progress?.total);
  if (progress?.total) {
    byId("bar-fill").style.width = Math.round((100 * progress.done) / progress.total) + "%";
    byId("bar-count").textContent = progress.done + " of " + progress.total;
  }
}

export const UNDO_SECONDS = 8;

export function undoToast(text, undo, seconds = UNDO_SECONDS) {
  const content = document.createElement("div");
  content.dataset.tone = "good";
  content.dataset.life = String(seconds * 1000);
  const label = document.createElement("span");
  label.className = "toast-text";
  label.textContent = text;
  label.title = text;
  const button = document.createElement("button");
  button.type = "button";
  button.className = "toast-undo";
  button.textContent = "Undo";
  let used = false;
  button.onclick = async () => {
    if (used) return;
    used = true;
    button.closest(".toast")?.remove();
    try {
      await undo();
    } catch (error) {
      toast(String(error), "bad");
    }
  };
  content.append(label, button);
  toast(content, "good", "undo|" + text + "|" + Date.now());
}
