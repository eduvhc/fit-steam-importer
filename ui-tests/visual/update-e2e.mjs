// Drives the real update toast in a test build (see scripts/update-e2e.ps1).
const { chromium } = await import("playwright");
const port = process.argv[2] || "9334";
const browser = await chromium.connectOverCDP("http://127.0.0.1:" + port);
const page = browser.contexts().flatMap((context) => context.pages()).find((item) => item.url().startsWith("http://tauri.localhost") || item.url().includes("index.html"));
if (!page) throw new Error("The test build's window was not found on the debugging port.");
await page.evaluate(() => localStorage.removeItem("fit.updateChecked"));
const direct = await page.evaluate(() => window.__TAURI__.core.invoke("update_check").then((value) => ({ value }), (error) => ({ error: String(error) })));
if (direct.error) throw new Error("The update check failed: " + direct.error);
const found = await page.evaluate(() => import("./updates.js").then((module) => module.checkForUpdates({ quiet: true })));
if (found?.version !== "9.9.9") throw new Error("The update was not found: " + JSON.stringify(found));
const seen = new Set();
for (let i = 0; i < 240; i++) {
  const text = await page.evaluate(() => document.querySelector('#toasts [data-key^="update|"] .toast-text')?.textContent || "");
  seen.add(text);
  if (text === "Update ready") break;
  if (!text) throw new Error("The update toast disappeared: " + [...seen].join(" / "));
  await page.waitForTimeout(250);
}
console.log("Toast states: " + [...seen].join(" / "));
if (!seen.has("Update ready")) throw new Error("The download did not finish.");
await page.evaluate(() => document.querySelector('#toasts [data-key^="update|"] .toast-undo').click());
console.log("Restart to update clicked.");
await browser.close().catch(() => {});
