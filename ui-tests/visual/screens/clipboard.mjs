import assert from "node:assert/strict";
import { base, mock } from "../harness.mjs";

export default async function clipboard({ browser }) {
  for (const host of ["Windows NT 10.0", "X11; Linux x86_64", "Macintosh; Intel Mac OS X"]) {
    await checkClipboard(browser, host);
  }
}

async function checkClipboard(browser, host) {
  const page = await browser.newPage({ viewport: { width: 760, height: 640 }, userAgent: "Mozilla/5.0 (" + host + ")" });
  page.setDefaultTimeout(4500);
  page.on("pageerror", error => { throw error; });
  await page.addInitScript(mock);
  await page.goto(base);
  await page.waitForSelector("#shelves .tile");
  assert.equal(await page.locator(".window-buttons").isVisible(), host.startsWith("Windows"));
  const list = page.getByRole("button", { name: "List view" });
  await list.click();
  await page.reload();
  await page.waitForSelector("#shelves .tile");
  assert.equal(await list.getAttribute("aria-pressed"), "true");
  await page.evaluate(() => {
    window.__replies.game_menu_state = { canTest: true, userAdmin: false, machineAdmin: false };
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
      writeText: async (value) => { window.lastCopy = value; }
    } });
  });
  const tile = page.locator("#shelves .tile").filter({ hasText: "Hades" }).first();
  assert.ok(await tile.locator(".tile-name").isVisible());
  assert.equal(await tile.locator(".tile-name").textContent(), "Hades");
  await tile.click({ button: "right" });
  await page.locator('#game-menu [data-action="copy"]').click();
  const expected = await tile.getAttribute("data-key");
  assert.equal(await page.evaluate(() => window.lastCopy), expected);
  await tile.click();
  await page.getByRole("tab", { name: "Files & artwork" }).click();
  const copy = page.locator("#hero-detail button").first();
  await page.evaluate(() => {
    navigator.clipboard.writeText = async () => { throw new Error("Permission denied"); };
    document.execCommand = (command) => {
      window.selectionCopy = command === "copy" && document.activeElement.value;
      return true;
    };
  });
  await copy.click();
  assert.equal(await page.evaluate(() => window.selectionCopy), expected);
  assert.equal(await page.locator(".copy-buffer").count(), 0);
  await page.evaluate(() => {
    delete navigator.clipboard;
    Object.defineProperty(navigator, "clipboard", { value: undefined });
    document.execCommand = () => false;
  });
  await copy.click();
  const field = page.locator(".copy-manual textarea");
  assert.equal(await field.inputValue(), expected);
  assert.ok((await page.locator(".copy-manual label").textContent()).includes(host.startsWith("Macintosh") ? "⌘ C" : "Ctrl+C"));
  assert.equal(await field.evaluate((el) => el.selectionEnd - el.selectionStart), expected.length);
  await page.keyboard.press("Escape");
  await page.close();
}
