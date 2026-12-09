// Screenshots and checks: search and deck. Runs in order on one page per window size (see shots.mjs).
import { now, problems } from "../harness.mjs";

export default async function ({ page, snap, width, height }) {
  await page.evaluate(() => {
    const data = new DataTransfer();
    data.items.add(new File(["MZ"], "game.exe"));
    document.dispatchEvent(new DragEvent("dragleave", { dataTransfer: data, bubbles: true }));
  });
  if (await page.evaluate(() => !document.getElementById("drop-overlay").hidden)) problems.push(`${width}x${height} drop overlay stays after the drag leaves`);
  await page.mouse.move(0, 0);
  await page.locator("body").focus().catch(() => {});
  await page.keyboard.press("Control+k");
  await page.keyboard.type("deck addr");
  await snap("palette", 200);
  await page.keyboard.press("Escape");
  await page.click("#home-search");
  await page.keyboard.type("game");
  await page.waitForTimeout(150);
  const found = await page.evaluate(() => [...document.querySelectorAll("#search-results .search-group, #search-results .search-option .search-label")].map((node) => (node.classList.contains("search-group") ? "#" : "") + node.textContent));
  if (found[0] !== "#Games" || !found.includes("#Settings") || !found.includes("Games from other folders") || found.indexOf("#Settings") < found.indexOf("#Games")) problems.push(`${width}x${height} title search groups: ${JSON.stringify(found)}`);
  await snap("search", 100);
  await page.keyboard.press("Control+a");
  await page.keyboard.type("deck addr");
  await page.waitForTimeout(100);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(400);
  const landed = await page.evaluate(() => [document.getElementById("settings-dialog").open, !document.querySelector('.settings-panel[data-panel="deck"]').hidden, document.getElementById("home-search").value]);
  if (!landed[0] || !landed[1] || landed[2]) problems.push(`${width}x${height} picking a setting from search: ${JSON.stringify(landed)}`);
  await page.evaluate(() => document.getElementById("settings-dialog").close());
  await page.mouse.move(0, 0);
  await page.evaluate(() => import("./deck-setup.js").then((module) => module.openDeckSetup()));
  await page.waitForTimeout(200);
  const sheet = await page.evaluate(() => [document.getElementById("deck-setup-how").textContent, [...document.querySelectorAll("#deck-setup-steps code")].map((node) => node.textContent).join("|"), document.getElementById("deck-setup-key").hidden, document.getElementById("deck-setup-trust").hidden]);
  if (sheet[0] !== "Fit signs in with the Deck password." || sheet[1] !== "passwd|sudo systemctl enable --now sshd" || sheet[2] || !sheet[3]) problems.push(`${width}x${height} deck setup sheet: ${JSON.stringify(sheet)}`);
  await snap("deck-setup", 100);
  await page.evaluate(() => {
    const original = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = (command, args) => (command === "deck_check" ? Promise.reject("The Deck's SSH host key changed. If you reset or reinstalled the Deck, open Settings → Steam Deck → Set up connection and choose Trust the new key.") : original(command, args));
    window.__restoreDeckInvoke = () => (window.__TAURI__.core.invoke = original);
  });
  await page.click("#deck-setup-test");
  await page.waitForTimeout(300);
  const trust = await page.evaluate(() => [document.getElementById("deck-setup-trust").hidden, document.getElementById("deck-setup-result").dataset.tone]);
  if (trust[0] || trust[1] !== "bad") problems.push(`${width}x${height} a host key change should offer Trust the new key: ${JSON.stringify(trust)}`);
  await snap("deck-setup-host-key", 100);
}
