import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { PAGES, LEGACY_PAGES, DEEP_LINKS, resolvePage, searchSettings, statusOf, STATUS } from "../ui/settings-model.js";
import { checklist } from "../ui/setup-model.js";
import { actionItems, settingItems, rankItems } from "../ui/palette-model.js";

const html = readFileSync(new URL("../ui/index.html", import.meta.url), "utf8");
const dialog = html.slice(html.indexOf('<dialog id="settings-dialog"'), html.indexOf("</dialog>", html.indexOf('<dialog id="settings-dialog"')));
const rust = readFileSync(new URL("../src-tauri/src/settings.rs", import.meta.url), "utf8");

const panels = Object.fromEntries(
  dialog
    .split('<section class="settings-panel" data-panel="')
    .slice(1)
    .map((chunk) => [chunk.slice(0, chunk.indexOf('"')), chunk]),
);

const strip = (text) => text.replace(/<[^>]+>/g, "").replace(/\s+/g, " ").trim();

function entries() {
  const list = [];
  for (const [page, body] of Object.entries(panels)) {
    const pageName = PAGES.find(([id]) => id === page)[1];
    for (const match of body.matchAll(/class="setting[ "][\s\S]*?(?=class="setting[ "]|<\/section>)/g)) {
      const block = match[0];
      const name = strip(block.match(/class="setting-name">([\s\S]*?)<\/span>/)?.[1] || block.match(/<label[^>]*>([\s\S]*?)<\/label>/)?.[1] || "");
      const description = strip(block.match(/class="setting-note"[^>]*>([\s\S]*?)<\/(?:span|p)>/)?.[1] || "");
      const key = block.match(/data-setting="(\w+)"/)?.[1] || "";
      if (name) list.push({ page, pageName, name, description, key });
    }
  }
  return list;
}

const camel = (snake) => snake.replace(/_(\w)/g, (_, letter) => letter.toUpperCase());
const rustKeys = [...rust.matchAll(/pub (\w+): /g)].map((match) => camel(match[1]));
// Saved but not a setting with its own control: lists edited elsewhere, and the file format version.
const LIST_MANAGED = new Set(["deckAuth", "deckExcluded", "deckExcludedGames", "deckIncluded", "extraGameFolders", "sshTipDismissed", "version"]);
const OLD_KEYS =
  "artworkToVibepollo closeGrace collectionOrder coverSize deckAutoSync deckBitrate deckEnabled deckFps deckHost deckKindCollections deckLocalCollection deckMoonlightHost deckResolution deckSteamCollection deckUser gamesFolder historyLength localCacheFirst maxCoverKb rescanOnChange restartIdleSteam scanOnStart settleSeconds sgdbEpilepsy sgdbHumor sgdbInFallback sgdbNsfw sgdbStaticOnly sgdbStyles showBadges sort uninstallPermanent windowTimeout".split(" ");

test("the sidebar is Overview, Library, Streaming, Steam Deck and About & logs, in sentence case", () => {
  const nav = [...dialog.matchAll(/<button data-panel="(\w+)"[^>]*>[\s\S]*?<\/span>([^<]+)<\/button/g)].map((match) => [match[1], match[2]]);
  assert.deepEqual(nav.map(([id]) => id), PAGES.map(([id]) => id));
  for (const [, label] of nav) assert.equal(label, label[0] + label.slice(1).replace(/\b(?!Deck|Steam)[A-Z]/g, (char) => char.toLowerCase()), label);
  assert.ok(nav.length <= 5);
  for (const [id] of PAGES) assert.ok(panels[id], "panel " + id);
});

test("every old setting key has a control on a page, and every saved key is reachable", () => {
  const shown = new Set(entries().map((entry) => entry.key).filter(Boolean));
  for (const key of OLD_KEYS) assert.ok(shown.has(key), key + " is missing from the new Settings");
  for (const key of rustKeys) assert.ok(shown.has(key) || LIST_MANAGED.has(key), key + " in settings.rs has no control");
  assert.ok(dialog.includes('id="deck-excluded"') && dialog.includes('id="extra-folders"'));
});

test("each setting has one short line, and Overview stays small", () => {
  for (const entry of entries()) {
    assert.ok(entry.description, entry.name + " has no description");
    assert.ok(entry.description.length <= 90, entry.name + " description is long");
  }
  for (const [page, body] of Object.entries(panels)) assert.match(body, /class="panel-intro"/, page + " has no intro line");
  assert.ok((panels.overview.match(/type="checkbox"/g) || []).length <= 3, "Overview has more than three toggles");
});

test("Advanced exists only inside Library, Streaming and Steam Deck, collapsed and last", () => {
  assert.ok(!panels.advanced, "there is no global Advanced page");
  assert.doesNotMatch(panels.overview, /<details/);
  for (const page of ["library", "streaming", "deck"]) {
    const body = panels[page];
    assert.equal((body.match(/class="advanced-section page-advanced"/g) || []).length, 1, page);
    const start = body.indexOf('class="advanced-section page-advanced"');
    assert.ok(body.lastIndexOf("</details>") > start && !/<div class="settings-group"/.test(body.slice(start)), page + " Advanced is not last");
    assert.ok(!/<details[^>]* open/.test(body), page + " Advanced starts open");
  }
  const after = (page) => panels[page].slice(panels[page].indexOf("page-advanced"));
  for (const key of ["rescanOnChange", "localCacheFirst", "windowTimeout", "settleSeconds", "closeGrace", "uninstallPermanent"]) assert.match(after("library"), new RegExp('data-setting="' + key + '"'), key);
  assert.match(after("library"), /What gets skipped/);
  assert.match(after("streaming"), /vibepollo-details[\s\S]*vibepollo-force-sync[\s\S]*artworkToVibepollo/);
  assert.match(after("deck"), /deckResolution[\s\S]*deckSteamCollection[\s\S]*danger-zone[\s\S]*deck-remove-all/);
});

test("file paths and app-level tools live in About & logs", () => {
  for (const page of ["overview", "library", "streaming", "deck"]) {
    const visible = panels[page].replace(/<details[\s\S]*<\/details>/, "");
    assert.doesNotMatch(visible, /%LOCALAPPDATA%|steam-details|data-open=/, page + " shows a file path outside Advanced");
  }
  for (const id of ["steam-details", "about-version", "open-troubleshoot", "open-report", "settings-clear-activity"]) assert.ok(panels.about.includes('id="' + id + '"'), id);
  assert.match(panels.about, /data-open="log"/);
  assert.match(panels.about, /Icon credits/);
  assert.match(panels.library, /id="open-fix-all"/);
  assert.match(panels.streaming, /id="clients-list"/);
});

test("search finds settings by name and by description", () => {
  const all = entries();
  assert.equal(searchSettings("bitrate", all)[0].name, "Stream bitrate");
  assert.equal(searchSettings("recycle bin", all)[0].key, "uninstallPermanent");
  assert.equal(searchSettings("ssh", all)[0].page, "deck");
  assert.equal(searchSettings("bitrate", all)[0].page, "deck");
  assert.equal(searchSettings("animated", all)[0].key, "sgdbStaticOnly");
  const scan = searchSettings("scan when", all).filter((entry) => entry.key === "scanOnStart");
  assert.equal(scan.length, 1);
  assert.equal(scan[0].page, "overview");
  assert.deepEqual(searchSettings("   ", all), []);
  assert.deepEqual(searchSettings("zzzz", all), []);
});

test("Ctrl+K lists every page and finds single settings", () => {
  const pages = actionItems().filter((item) => item.id.startsWith("settings:")).map((item) => item.id.slice(9));
  assert.deepEqual(pages, PAGES.map(([id]) => id));
  const items = [...actionItems(), ...settingItems(entries())];
  const hit = rankItems("bitrate", items)[0];
  assert.equal(hit.kind, "setting");
  assert.equal(hit.label, "Stream bitrate");
});

test("old panel names and deep links open the right page and section", () => {
  for (const [old, page] of Object.entries(LEGACY_PAGES)) assert.equal(resolvePage(old), page, old);
  assert.equal(resolvePage("nonsense"), "overview");
  for (const [name, [page, selector]] of Object.entries(DEEP_LINKS)) {
    const needle = selector.startsWith("#") ? 'id="' + selector.slice(1) + '"' : selector.slice(1, -1);
    assert.ok(panels[page].includes(needle), name + " → " + page + " has no " + selector);
  }
});

test("status chips use three words and tones", () => {
  const rows = checklist({ integrations: { steam: { account: "1" }, vibepolloUser: "", sgdbKey: false }, settings: { deckEnabled: false, gamesFolder: "D:/Games" }, folderKind: "dir" });
  const by = Object.fromEntries(rows.map((row) => [row.id, statusOf(row).label]));
  assert.deepEqual(by, { steam: "Connected", vibepollo: "Needs attention", sgdb: "Off", deck: "Off", folder: "Connected" });
  assert.deepEqual(Object.values(STATUS).map((item) => item.label), ["Connected", "Needs attention", "Off"]);
});

test("sidebar icons come from the stylesheet, since the app's CSP blocks inline styles", () => {
  assert.doesNotMatch(dialog, /style="/);
  const css = readFileSync(new URL("../ui/style.css", import.meta.url), "utf8");
  for (const [id] of PAGES) assert.ok(css.includes('.settings-nav [data-panel="' + id + '"] .icon { --icon: url('), id);
});
