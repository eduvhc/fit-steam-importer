// 200% text zoom: a 1280x800 window at 200% is 640x400 CSS pixels. Main screens must still fit, with nothing clipped.
import path from "node:path";
import { audit, base, checkLayout, mock, out, problems, shots } from "../harness.mjs";

export default async function ({ browser }) {
  const zoom = await browser.newPage({ viewport: { width: 640, height: 400 }, deviceScaleFactor: 2 });
  zoom.on("pageerror", (error) => problems.push(`zoom: page error ${error.message}`));
  await zoom.addInitScript(mock);
  await zoom.goto(base);
  await zoom.waitForSelector("#shelves .tile");
  const zoomShot = async (name) => {
    await zoom.waitForTimeout(250);
    const file = path.join(out, `zoom200-${name}.png`);
    await zoom.screenshot({ path: file });
    shots.push(file);
    problems.push(...(await zoom.evaluate(checkLayout)).map((item) => `200% zoom ${name}: ${item}`));
    await audit(zoom, "zoom200-" + name);
  };
  await zoomShot("home");
  await zoom.evaluate(() => import("./settings.js").then((module) => module.openSettings("about")));
  await zoomShot("settings-about");
  await zoom.evaluate(() => document.getElementById("settings-dialog").close());
  // Keyboard only: Tab to a cover, open its menu with Shift+F10, reach Add to collection.
  await zoom.evaluate(() => document.querySelector("#shelves .tile").focus());
  await zoom.keyboard.press("Shift+F10");
  await zoom.waitForTimeout(150);
  const menu = await zoom.evaluate(() => ({ open: !document.getElementById("game-menu")?.hidden, focus: document.activeElement?.textContent?.trim(), add: !!document.querySelector('#game-menu [data-action="collection-open"]') }));
  if (!menu.open || !menu.add) problems.push("keyboard: Shift+F10 on a cover did not open its menu with Add to collection " + JSON.stringify(menu));
  await zoomShot("keyboard-menu");
  await zoom.keyboard.press("Escape");
  await zoom.close();
}
