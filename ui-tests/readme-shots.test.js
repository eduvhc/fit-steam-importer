import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";

const source = fs.readFileSync(new URL("../scripts/readme-shots.mjs", import.meta.url), "utf8");

test("README screenshots use only the sample library, never the real app", () => {
  assert.doesNotMatch(source, /APPDATA|USERPROFILE|homedir|AppData|real-check|real-after|visual[\/]+out/i);
  assert.doesNotMatch(source, /https?:\/\/(?!127\.0\.0\.1|localhost|x")/, "no remote art");
  assert.match(source, /addInitScript\(mock\)/, "drives the mocked __TAURI__");
  for (const call of source.matchAll(/readFileSync\(([^)]*)\)/g)) assert.equal(call[1].trim(), "file", "reads only files served from ui/");
  for (const name of fs.readdirSync(new URL("../docs/media/features/", import.meta.url))) assert.match(fs.readFileSync(new URL("../README.md", import.meta.url), "utf8"), new RegExp("features/" + name.replace(".", "\.")), name + " is used by the README");
});
