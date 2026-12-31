import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";

const css = fs.readFileSync(new URL("../ui/shell/theme.css", import.meta.url), "utf8");

function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
const ratio = (a, b) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

for (const [, light, rules] of css.matchAll(/:root(\[data-theme="light"\])?\s*\{([^}]*)\}/g)) {
  const tokens = Object.fromEntries([...rules.matchAll(/--([a-z0-9-]+):\s*(#[0-9a-f]{6})\b/gi)].map(([, key, value]) => [key, value]));
  test("text reaches 4.5:1 on every " + (light ? "light" : "dark") + " surface", () => {
  for (const text of ["text", "muted", "dim", "accent", "ok", "warn", "bad"])
    for (const surface of ["page", "page-deep", "panel", "surface", "surface-2", "frame", "sidebar"]) {
      assert.ok(tokens[text] && tokens[surface], text + " on " + surface);
      const value = ratio(tokens[text], tokens[surface]);
      assert.ok(value >= 4.5, `--${text} ${tokens[text]} on --${surface} ${tokens[surface]} is ${value.toFixed(2)}:1`);
    }
  });
}
