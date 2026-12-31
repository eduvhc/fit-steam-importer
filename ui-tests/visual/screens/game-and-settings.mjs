// Screenshots and checks: game and settings. Runs in order on one page per window size (see shots.mjs).
import { problems } from "../harness.mjs";

export default async function ({ page, snap, width, height }) {
  await page.evaluate(() => { document.querySelector("main").scrollTop = 0; });
  await snap("game");
  if (await page.evaluate(() => !document.getElementById("grid-view").hidden || document.getElementById("game-view").hidden)) problems.push(`${width}x${height} clicking a cover did not open the game`);
  const backEdge = await page.evaluate(() => {
    const back = document.getElementById("back-to-grid").getBoundingClientRect().left + 8;
    const search = document.querySelector(".title-search").getBoundingClientRect().left;
    return { back, search, hidden: document.querySelector(".title-search").getClientRects().length === 0 };
  });
  if (!backEdge.hidden && Math.abs(backEdge.back - backEdge.search) > 1) problems.push(`${width}x${height} the back link text ${backEdge.back} does not line up with search ${backEdge.search}`);

  await page.evaluate(() => import("./settings.js").then((module) => module.openSettings("overview")));
  await page.evaluate(() => document.querySelector("#settings-dialog input[type=number], #settings-dialog input")?.focus());
  await snap("settings");
  await page.evaluate(() => import("./activity.js").then((module) => { for (const text of ["First test notification", "Second test notification", "Test notification from Settings"]) module.toast(text, "good"); }));
  await page.waitForTimeout(300);
  const onTop = await page.evaluate(() => {
    const item = [...document.querySelectorAll("#toasts .toast")].at(-1);
    if (!item) return "no toast";
    const box = item.getBoundingClientRect();
    if (box.height > 100) return "stretched notification";
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return item.contains(hit) ? "ok" : "covered by " + (hit?.id || hit?.className || hit?.tagName);
  });
  if (onTop !== "ok") problems.push(`${width}x${height} toast over Settings: ${onTop}`);
  await snap("settings-toast", 50);
  await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
  await page.evaluate(() => { window.__replies.update_check = { version: "1.1.0", current: "1.0.0" }; return import("./updates.js").then((module) => module.checkForUpdates({ quiet: true })); });
  const updateText = () => page.evaluate(() => [...document.querySelectorAll("#toasts .toast")].map((item) => item.querySelector(".toast-text").textContent + "|" + (item.querySelector(".toast-undo").hidden ? "" : item.querySelector(".toast-undo").textContent)).join());
  await page.waitForTimeout(150);
  const downloading = await updateText();
  if (downloading !== "Downloading update · 42%|") problems.push(`${width}x${height} update progress: ${JSON.stringify(downloading)}`);
  await snap("update-downloading", 0);
  await page.waitForTimeout(700);
  const ready = await updateText();
  if (ready !== "Update ready|Restart to update") problems.push(`${width}x${height} update ready: ${JSON.stringify(ready)}`);
  await snap("update-available", 50);
}
