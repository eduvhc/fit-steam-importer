// Send to Deck on the game page: every state of a copy, live updates while copying, and the buttons' commands.
import { base, mock, out, problems } from "../harness.mjs";

export default async function ({ browser }) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  await page.addInitScript(mock);
  await page.goto(base);
  await page.waitForSelector("#shelves .tile");
  let seq = 9500;
  const game = { name: "Copy Test", shortcut_id: 9950, target: "D:\\Games\\Copy Test\\game.exe", folder: "D:\\Games\\Copy Test", vibepollo: "added", deck: true };
  const show = (deck_copy) =>
    page.evaluate(([body, seq]) => window.__fitEvents["fit://delta"]({ payload: { seq, ...body } }), [{ upsert: [{ ...game, ...(deck_copy ? { deck_copy } : {}) }] }, ++seq]).then(() => page.waitForTimeout(200));
  await show(null);
  await page.evaluate(() => [...document.querySelectorAll("#shelves .tile")].find((tile) => tile.textContent.includes("Copy Test"))?.click());
  await page.waitForTimeout(300);
  const box = () => page.evaluate(() => {
    const box = document.getElementById("deck-copy");
    const rect = box.getBoundingClientRect();
    const steps = document.getElementById("availability").getBoundingClientRect();
    return { hidden: box.hidden, text: box.textContent, buttons: [...box.querySelectorAll("button")].map((button) => button.textContent), left: rect.left - steps.left, right: rect.right - steps.right, bar: !!box.querySelector("progress") };
  });
  const GB = 1024 ** 3;
  const states = [
    ["none", null, ["Send to Deck"]],
    ["copying", { state: "copying", done: 3.2 * GB, pending: 12 * GB, total: 12 * GB, free: 48 * GB, note: "52 MB/s · about 3 min left" }, ["Stop"]],
    ["synced", { state: "synced", done: 0, pending: 0, total: 12 * GB, free: 36 * GB, note: "" }, ["Verify", "Remove from Deck"]],
    ["outdated", { state: "outdated", done: 0, pending: 310 * 1024 ** 2, total: 12 * GB, free: 36 * GB, note: "Changed on the PC" }, ["Update now", "Remove from Deck"]],
    ["failed", { state: "failed", done: 0, pending: 0, total: 12 * GB, free: 1 * GB, note: "Not enough space on the Deck for Copy Test. It needs 8.8 GB more and has 1.0 GB free (Fit keeps 1.0 GB spare)." }, ["Try again", "Remove from Deck"]],
    ["waiting", { state: "waiting", done: 0, pending: 0, total: 12 * GB, free: 36 * GB, note: "The Deck is offline. The copy is checked again when it is back." }, ["Try again", "Remove from Deck"]],
  ];
  for (const [name, copy, buttons] of states) {
    await show(copy);
    const seen = await box();
    if (seen.hidden) problems.push(`deck copy ${name}: the block is hidden`);
    if (seen.buttons.join("|") !== buttons.join("|")) problems.push(`deck copy ${name}: buttons ${seen.buttons.join(", ")} instead of ${buttons.join(", ")}`);
    if (Math.abs(seen.left) > 1 || Math.abs(seen.right) > 1) problems.push(`deck copy ${name}: not aligned with the steps above (${seen.left}px left, ${seen.right}px right)`);
    if (seen.bar !== (name === "copying")) problems.push(`deck copy ${name}: progress bar ${seen.bar ? "shown" : "missing"}`);
    await page.locator(".availability-block").screenshot({ path: `${out}/deck-copy-${name}-1280x800.png` });
  }
  await show({ state: "copying", done: 6 * GB, pending: 12 * GB, total: 12 * GB, free: 48 * GB, note: "" });
  if (!(await box()).text.includes("50%")) problems.push("deck copy: a live progress update did not reach the page");
  const bar = await page.locator("#deck-copy progress").elementHandle();
  await page.focus("#deck-copy button");
  await show({ state: "copying", done: 9 * GB, pending: 12 * GB, total: 12 * GB, free: 48 * GB, note: "" });
  if (!await bar.evaluate((node) => node.isConnected && node.value === 0.75 && document.activeElement.matches("#deck-copy button")))
    problems.push("deck copy: progress replaced the bar or lost keyboard focus");
  await show(null);
  await page.evaluate(() => (window.__calls = []));
  await page.click("#deck-copy button");
  await page.waitForTimeout(100);
  const sent = await page.evaluate(() => (window.__calls || []).find(([command]) => command === "deck_copy_send"));
  if (!sent) problems.push("deck copy: Send to Deck did not call deck_copy_send");
  await page.close();
}
