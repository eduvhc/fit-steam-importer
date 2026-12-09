// Screenshots and checks: library. Runs in order on one page per window size (see shots.mjs).
import { collectionChecks, games, problems, refreshChecks, run } from "../harness.mjs";

export default async function ({ page, snap, width, height }) {
  await page.evaluate(() => { window.__replies.update_check = null; });
  await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));

  if (width < 2560) {
    for (const panel of ["library", "streaming", "deck", "about"]) {
      await page.evaluate((panel) => import("./settings.js").then((module) => module.openSettings(panel)), panel);
      await snap("settings-" + panel, 300);
      if (panel === "about") continue;
      await page.evaluate(() => document.querySelectorAll("#settings-dialog details.advanced-section").forEach((item) => (item.open = true)));
      await snap("settings-" + panel + "-advanced", 200);
      await page.evaluate(() => document.querySelectorAll("#settings-dialog details.advanced-section").forEach((item) => (item.open = false)));
    }
    await page.evaluate(() => import("./settings.js").then((module) => module.openSettings("streaming")));
    await page.waitForTimeout(300);
    const rows = await page.evaluate(() => [...document.querySelectorAll("#clients-list .client-row")].map((row) => row.querySelectorAll("button").length + (row.matches("button") ? 1 : 0)));
    if (!rows.length || rows.some((count) => count !== 1)) problems.push(`${width}x${height} device rows should have exactly one action: ${JSON.stringify(rows)}`);
    await page.click("#clients-list .client-row");
    await snap("client-sheet", 300);
    const sheetState = await page.evaluate(() => [document.querySelectorAll("#client-dialog input[type=radio]").length, document.querySelector("#client-dialog .client-customize")?.open, document.querySelector("#client-dialog .text-danger")?.textContent, document.querySelector("#client-dialog .client-display")?.open, [...document.querySelectorAll("#client-dialog legend, #client-dialog summary, #client-dialog h3")].map((node) => node.textContent.split(" ·")[0])]);
    if (sheetState[0] !== 2 || sheetState[1] !== false || !/Unpair/.test(sheetState[2]) || sheetState[3] !== false || sheetState[4].join() !== "Access,Customize,Display,Device") problems.push(`${width}x${height} device sheet: ${JSON.stringify(sheetState)}`);
    await page.evaluate(() => { document.querySelectorAll("#client-dialog details").forEach((item) => (item.open = true)); });
    await snap("client-sheet-customize", 200);
    await page.keyboard.press("Escape");
    await page.waitForTimeout(150);
    if (await page.evaluate(() => document.getElementById("client-dialog").open)) problems.push(`${width}x${height} Escape did not close the device sheet`);
    await page.evaluate(() => document.querySelector("dialog.settings")?.close());
    await page.locator("body").focus().catch(() => {});
    await page.keyboard.press("Control+k");
    await page.keyboard.type("bitrate");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(400);
    const jumped = await page.evaluate(() => [document.querySelector('.settings-panel[data-panel="deck"]').hidden, document.activeElement?.dataset.setting]);
    if (jumped[0] || jumped[1] !== "deckBitrate") problems.push(`${width}x${height} Ctrl+K bitrate did not jump to the setting: ${JSON.stringify(jumped)}`);
  }
  if (width === 1280) {
    for (const [link, target, key] of [["deck-settings", "deck", "deckEnabled"], ["sgdb-key", "library", null], ["games-folder", "library", "gamesFolder"]]) {
      const state = await page.evaluate(async ([link, page]) => {
        const module = await import("./settings.js");
        await module.openLink(link);
        await new Promise((done) => setTimeout(done, 100));
        return [document.querySelector('.settings-panel[data-panel="' + page + '"]').hidden, document.activeElement?.dataset.setting ?? document.activeElement?.id];
      }, [link, target]);
      if (state[0] || (key && state[1] !== key)) problems.push(`deep link ${link} did not open ${target}: ${JSON.stringify(state)}`);
    }
  }
  await page.evaluate(() => document.querySelector("dialog.settings")?.close());

  await page.evaluate(() => import("./library.js").then((module) => module.showGrid()));
  await page.click("#open-events");
  await snap("events", 300);
  const drawer = await page.evaluate(() => [document.getElementById("events-drawer").hidden, [...document.querySelectorAll("#activity-list .entry strong")].map((node) => node.textContent)[0], [...document.querySelectorAll("#activity-list .entry-action")].map((node) => node.textContent)]);
  if (drawer[0] || !/Vibepollo|not/.test(drawer[1] || "")) problems.push(`${width}x${height} recent activity drawer should open with problems first: ${JSON.stringify(drawer)}`);
  if (!drawer[2].includes("View sync steps")) problems.push(`${width}x${height} the drawer has no View sync steps action`);
  await page.click("#events-all");
  await snap("events-all", 200);
  await page.locator("#activity-list .entry-action", { hasText: "View sync steps" }).first().click();
  await page.waitForTimeout(300);
  const stepsOpen = await page.evaluate(() => [document.getElementById("deck-run-dialog").open, document.getElementById("events-drawer").hidden]);
  if (!stepsOpen[0] || !stepsOpen[1]) problems.push(`${width}x${height} View sync steps from the drawer: ${JSON.stringify(stepsOpen)}`);
  await page.evaluate(() => document.getElementById("deck-run-dialog")?.close());
  await page.click("#open-events");
  await page.keyboard.press("Escape");
  if (!(await page.evaluate(() => document.getElementById("events-drawer").hidden))) problems.push(`${width}x${height} Escape did not close the drawer`);

  await page.evaluate(() => import("./deck-run.js").then((module) => module.openLastRun()));
  await snap("steps", 400);
  await page.evaluate(() => document.getElementById("deck-run-dialog")?.close());

  if (width === 1280 || width === 1920) await collectionChecks(page, `${width}x${height}`, snap);
  if (width === 1280) await refreshChecks(page, `${width}x${height}`);
}
