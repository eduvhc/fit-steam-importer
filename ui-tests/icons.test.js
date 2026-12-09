import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { tileFor, AREAS } from "../ui/activity-model.js";
import { ICON_FILES, iconUrl, deviceIcon } from "../ui/icons.js";

const covers = new Map([["app:1", "cover.png"], ["D:/Hades", "hades.png"]]);

test("no system entry renders a cover, even when it names a game with one", () => {
  for (const area of Object.keys(AREAS).filter((name) => name !== "game")) {
    const entry = { area, game: "app:1", message: "Something" };
    assert.deepEqual(tileFor(entry, covers), { kind: "icon", area });
  }
  for (const message of ["Steam Deck sync finished", "Vibepollo signed in", "Collections synced", "Steam restarted", "Cover cache rebuilt"])
    assert.equal(tileFor({ kind: "info", message }, covers).kind, "icon");
});

test("game entries keep their covers and fall back to an icon", () => {
  assert.deepEqual(tileFor({ game: "app:1", message: "Added" }, covers), { kind: "cover", src: "cover.png" });
  assert.deepEqual(tileFor({ game: "D:/Missing", message: "Added" }, covers), { kind: "icon", area: "game" });
});

test("every icon name points at a bundled, script-free SVG", () => {
  for (const name of Object.keys(ICON_FILES)) {
    const file = new URL("../ui/" + iconUrl(name), import.meta.url);
    const text = fs.readFileSync(file, "utf8");
    assert.match(text, /^<svg[\s>]/);
    assert.doesNotMatch(text, /<script|foreignObject|\son[a-z]+=|javascript:|xlink|<!--|href=/i);
  }
  for (const area of Object.keys(AREAS)) assert.ok(ICON_FILES[area], area);
});

test("client devices get a device icon", () => {
  assert.equal(deviceIcon({ name: "Steam Deck" }), "deck");
  assert.equal(deviceIcon({ name: "Pixel 8" }), "phone");
  assert.equal(deviceIcon({ name: "Living room Shield TV" }), "tv");
  assert.equal(deviceIcon({ name: "Office PC" }), "desktop");
});

test("every bundled SVG is clean, and the generic UI icons are Fluent", () => {
  const dir = new URL("../ui/icons/", import.meta.url);
  for (const name of fs.readdirSync(dir).filter((file) => file.endsWith(".svg"))) {
    const text = fs.readFileSync(new URL(name, dir), "utf8");
    assert.match(text, /^<svg[\s>]/, name);
    assert.doesNotMatch(text, /<script|foreignObject|\son[a-z]+=|javascript:|xlink|<!--|href=|<style|url\((?!#)/i, name);
  }
  for (const name of ["sidebar", "search", "history", "system", "minimize", "maximize", "close", "library", "collections", "game", "check", "stream"]) assert.match(ICON_FILES[name], /^fluent-/, name);
  assert.equal(ICON_FILES.vibepollo, "stream-host");
  assert.equal(ICON_FILES.moonlight, "stream-client");
  for (const name of fs.readdirSync(dir)) assert.doesNotMatch(name, /^(vibepollo|moonlight)\.svg$/, "GPL icons are gone");
  const css = fs.readFileSync(new URL("../ui/style.css", import.meta.url), "utf8");
  for (const [, file] of css.matchAll(/url\("icons\/([^"]+)"\)/g)) assert.ok(fs.existsSync(new URL(file, dir)), file);
});

test("covers without art get a stable hue and a monogram", async () => {
  const { hueOf, initialOf } = await import("../ui/library/cover.js");
  assert.equal(hueOf("Portal"), hueOf("Portal"));
  for (const name of ["a", "Game 1", "Ünïcode"]) assert.ok(hueOf(name) >= 185 && hueOf(name) < 255);
  assert.equal(initialOf("  ötzi"), "Ö");
  assert.equal(initialOf("!!!"), "");
});

test("cover tilt stays within 6 degrees and maps the sheen to the pointer", async () => {
  globalThis.matchMedia ??= () => ({ matches: false });
  const { tiltAt } = await import("../ui/library/tilt.js");
  const box = { left: 0, top: 0, width: 100, height: 150 };
  assert.deepEqual(tiltAt(box, 50, 75), { rotateX: -0, rotateY: 0, sheenX: 50, sheenY: 50 });
  const corner = tiltAt(box, 500, -500);
  assert.equal(corner.rotateY, 6);
  assert.equal(corner.rotateX, 6);
  assert.equal(corner.sheenX, 100);
});
