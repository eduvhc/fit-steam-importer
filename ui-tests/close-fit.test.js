import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";

const script = new URL("../scripts/close-fit.ps1", import.meta.url);
const source = fs.readFileSync(script, "utf8");
const shell = process.platform === "win32" ? "powershell" : null;

test("close-fit logs the hwnd it targets and whether WM_CLOSE was posted", () => {
  assert.match(source, /WM_CLOSE to hwnd 0x\{0:X\}/);
  assert.match(source, /'posted' \} else \{ 'not posted' \}/);
  assert.match(source, /SetLastError = true\)\] public static extern bool PostMessage/);
});

test("close-fit reads Close held from the tracing log too", () => {
  assert.match(source, /'logs'\) -Filter 'fit\.\*\.log'/);
  assert.match(source, /INFO \(Close held: \.\*\)/);
});

test("a Fit whose WebView2 has no renderer is reported as stuck at startup", { skip: !shell }, () => {
  const path = script.pathname.replace(/^\/([A-Za-z]:)/, "$1");
  const run = (list) => execFileSync(shell, ["-NoProfile", "-Command", `. '${path}'; Test-StuckWebView @(${list})`], { encoding: "utf8" }).trim();
  const browser = "[pscustomobject]@{ CommandLine = 'msedgewebview2.exe --embedded-browser-webview=1' }";
  const gpu = "[pscustomobject]@{ CommandLine = 'msedgewebview2.exe --type=gpu-process' }";
  const renderer = "[pscustomobject]@{ CommandLine = 'msedgewebview2.exe --type=renderer' }";
  assert.equal(run(`${browser}, ${gpu}`), "True", "browser and GPU but no page: stuck");
  assert.equal(run(`${browser}, ${gpu}, ${renderer}`), "False", "a page renderer: started");
  assert.equal(run("$null"), "False", "no WebView2 yet: not judged");
});
