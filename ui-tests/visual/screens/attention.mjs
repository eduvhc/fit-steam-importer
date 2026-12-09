// The attention pill: dismissing hides it, a new count brings it back, and it stays hidden at 0.
import { base, mock, out, problems } from "../harness.mjs";

export default async function ({ browser }) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  await page.addInitScript(mock);
  await page.goto(base);
  await page.waitForSelector("#shelves .tile");
  let seq = 9000;
  const delta = (body) => page.evaluate(([body, seq]) => window.__fitEvents["fit://delta"]({ payload: { seq, ...body } }), [body, ++seq]).then(() => page.waitForTimeout(150));
  const pill = () => page.evaluate(() => [!document.getElementById("attention-banner").hidden, document.getElementById("attention-text").textContent]);
  const expect = async (shown, step) => {
    const [visible, text] = await pill();
    if (visible !== shown) problems.push(`attention pill ${step}: expected ${shown ? "shown" : "hidden"}, got ${visible ? "shown" : "hidden"} (${text})`);
  };

  await expect(true, "at start");
  await page.click("#attention-dismiss");
  await expect(false, "after dismiss");
  await delta({ upsert: [] , status: { busy: false } });
  await expect(false, "after an unrelated update");
  await delta({ upsert: [{ name: "Broken Cover", shortcut_id: 9901, target: "D:\Games\Broken\b.exe", vibepollo: "added", cover_issue: "Vibepollo has no cover" }] });
  await expect(true, "when the count goes up");
  await delta({ order: [] });
  await expect(false, "at 0");
  await delta({ upsert: [{ name: "Broken Again", shortcut_id: 9902, target: "D:\Games\Again\a.exe", vibepollo: "added", cover_issue: "Vibepollo has no cover" }] });
  await expect(true, "when something needs attention again");

  // The SSH Toggle tip on the Deck page: shown with a Deck, closed for good with its ×.
  await page.evaluate(() => import("./settings.js").then((module) => module.openSettings("deck")));
  await page.waitForTimeout(300);
  const tip = () => page.evaluate(() => !document.getElementById("ssh-tip").hidden);
  if (!(await tip())) problems.push("SSH Toggle tip should show on the Deck page when a Deck is set up");
  await page.screenshot({ path: out + "/ssh-tip-1280x800.png" });
  await page.click("#ssh-tip-dismiss");
  const saved = await page.evaluate(() => (window.__calls || []).some(([command, args]) => command === "settings_save" && args?.settings?.sshTipDismissed === true));
  if (await tip()) problems.push("SSH Toggle tip should hide after closing it");
  if (!saved) problems.push("closing the SSH Toggle tip should save sshTipDismissed");
  await page.close();
}
