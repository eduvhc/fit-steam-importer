import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const pages = ["README.md", ...fs.readdirSync(path.join(root, "docs")).filter((name) => name.endsWith(".md")).map((name) => "docs/" + name)];

const slug = (heading) => heading.trim().toLowerCase().replace(/[^\p{L}\p{N} _-]/gu, "").replace(/ /g, "-");
const anchors = (file) => {
  const text = fs.readFileSync(file, "utf8").replace(/```[\s\S]*?```/g, "");
  return new Set([...text.matchAll(/^#{1,6} (.+)$/gm)].map((match) => slug(match[1])));
};
const targets = (text) => {
  const clean = text.replace(/```[\s\S]*?```/g, "").replace(/`[^`\n]*`/g, "");
  return [...clean.matchAll(/\]\(([^)\s]+)\)/g), ...clean.matchAll(/(?:src|srcset|href)="([^"]+)"/g)].map((match) => match[1]);
};

test("every link and image in the README and docs resolves", () => {
  const broken = [];
  for (const page of pages) {
    const file = path.join(root, page);
    for (const target of targets(fs.readFileSync(file, "utf8"))) {
      if (/^(https?:|mailto:)/.test(target)) continue;
      const [where, hash] = target.split("#");
      const resolved = where ? path.resolve(path.dirname(file), decodeURIComponent(where)) : file;
      if (!fs.existsSync(resolved)) { broken.push(page + " → " + target); continue; }
      if (hash && resolved.endsWith(".md") && !anchors(resolved).has(hash)) broken.push(page + " → " + target + " (no such heading)");
    }
  }
  assert.deepEqual(broken, []);
});

test("every user guide is linked from the README", () => {
  const readme = fs.readFileSync(path.join(root, "README.md"), "utf8");
  for (const page of pages.filter((name) => name.startsWith("docs/"))) assert.ok(readme.includes("(" + page + ")"), page + " is not in the README docs index");
});

test("the docs hold no private network addresses", () => {
  for (const page of pages) {
    const text = fs.readFileSync(path.join(root, page), "utf8");
    assert.doesNotMatch(text, /\b(?:192\.168|10\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01]))\.\d{1,3}\.\d{1,3}\b/, page);
  }
});

test("every troubleshooter Help link points at a real section", () => {
  const source = fs.readFileSync(path.join(root, "src-tauri/src/troubleshoot.rs"), "utf8");
  const wanted = new Set([...source.matchAll(/Some\("([a-z0-9-]+)"\),?\s*\)/g)].map((match) => match[1]).filter((name) => name.includes("-") && !["redetect-steam", "deck-setup", "vibepollo-sign-in", "repair-settings", "restore-settings", "clear-store-cache"].includes(name)));
  const have = anchors(path.join(root, "docs/troubleshooting.md"));
  assert.ok(wanted.size >= 7, [...wanted].join(","));
  for (const anchor of wanted) assert.ok(have.has(anchor), anchor);
});
