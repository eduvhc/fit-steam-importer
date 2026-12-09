// Screenshots and checks: dialogs. Runs in order on one page per window size (see shots.mjs).
import { long } from "../harness.mjs";

export default async function ({ page, snap, width, height }) {

  await page.evaluate((name) => import("./uninstall.js").then((module) => module.openUninstall({ name, shortcut_id: 8, target: "D:\\Games\\Long\\game.exe" })), long);
  await snap("uninstall", 400);
  const confirmColors = await page.locator("#uninstall-confirm").evaluate((node) => { const style = getComputedStyle(node); return [style.color, style.backgroundColor]; });
  if (confirmColors[0] === confirmColors[1]) fail("the Uninstall button's label has the same colour as its background: " + confirmColors[0]);
  await page.evaluate(() => document.getElementById("uninstall-dialog")?.close());
  await page.evaluate(() => import("./fix-all.js").then((module) => module.openFixAll()));
  await snap("fix-all", 400);
  await page.evaluate(() => document.getElementById("fix-all-dialog")?.close());
  await page.evaluate(() => {
    const data = new DataTransfer();
    data.items.add(new File(["MZ"], "game.exe"));
    document.dispatchEvent(new DragEvent("dragenter", { dataTransfer: data, bubbles: true }));
  });
  await snap("drop", 200);
}
