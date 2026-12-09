import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";

const source = fs.readFileSync(new URL("../scripts/readme-shots.mjs", import.meta.url), "utf8");

test("README screenshots use only the sample library, never the real app", () => {
  assert.doesNotMatch(source, /APPDATA|USERPROFILE|homedir|AppData|real-check|real-after|visual[\/]+out/i);
  for (const [url] of source.matchAll(/https?:\/\/[^\s"'`]+/g)) assert.match(url, /^(https:\/\/cdn\.cloudflare\.steamstatic\.com\/steam\/apps\/|https:\/\/localhost:47990$|http:\/\/127\.0\.0\.1|http:\/\/x)/, "only Steam's public CDN for game art: " + url);
  assert.match(source, /const cache = path\.join\(os\.tmpdir\(\), "fit-readme-art"\)/, "art is cached outside the repo");
  assert.match(source, /if \(!sample\) \{[\s\S]*?fetch\(CDN/, "the CDN is used only in the real-art mode");
  assert.equal([...source.matchAll(/fetch\(/g)].length, 1, "one download site");
  assert.match(source, /addInitScript\(mock\)/, "drives the mocked __TAURI__");
  for (const call of source.matchAll(/readFileSync\(([^)]*)\)/g)) assert.equal(call[1].trim(), "file", "reads only files served from ui/");
  for (const name of fs.readdirSync(new URL("../docs/media/features/", import.meta.url))) assert.match(fs.readFileSync(new URL("../README.md", import.meta.url), "utf8"), new RegExp("features/" + name.replace(".", "\.")), name + " is used by the README");
});
