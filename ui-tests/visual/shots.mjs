// Screenshots, layout, hover, axe and performance checks against the mocked app. Each screen lives in
// screens/*.mjs and runs in order on one page per window size; harness.mjs holds the shared setup.
import fs from "node:fs";
import path from "node:path";
import { audit, axeFindings, base, checkLayout, chromium, hoverOut, hoverPairs, mock, out, problems, server, shots, sizes } from "./harness.mjs";
import appearance from "./screens/appearance.mjs";
import zoom from "./screens/zoom.mjs";
import responsive from "./screens/responsive.mjs";
import perf from "./perf.mjs";
import attention from "./screens/attention.mjs";
import clipboard from "./screens/clipboard.mjs";
import deckCopy from "./screens/deck-copy.mjs";
import alignment from "./screens/alignment.mjs";
import home from "./screens/home.mjs";
import gameAndSettings from "./screens/game-and-settings.mjs";
import library from "./screens/library.mjs";
import dialogs from "./screens/dialogs.mjs";
import searchAndDeck from "./screens/search-and-deck.mjs";
import keyboardAndA11y from "./screens/keyboard-and-a11y.mjs";

const SCREENS = [home, gameAndSettings, library, dialogs, searchAndDeck, keyboardAndA11y];

const browser = await chromium.launch();
for (const [width, height] of sizes) {
  const page = await browser.newPage({ viewport: { width, height } });
  page.on("pageerror", (error) => problems.push(`${width}: page error ${error.message}`));
  await page.addInitScript(mock);
  await page.goto(base);
  await page.waitForSelector("#shelves .tile", { timeout: 10000 });
  await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
  const snap = async (name, settle = 250) => {
    await page.waitForTimeout(settle);
    const file = path.join(out, `${name}-${width}x${height}.png`);
    await page.screenshot({ path: file });
    shots.push(file);
    problems.push(...(await page.evaluate(checkLayout)).map((item) => `${width}x${height} ${name}: ${item}`));
    if (width === 1280) await audit(page, name);
  };

  await page.mouse.move(0, 0);
  for (const screen of SCREENS) await screen({ page, snap, width, height });
  await page.close();
}
await appearance({ browser });
await zoom({ browser });
await attention({ browser });
await clipboard({ browser });
await deckCopy({ browser });
await alignment({ browser });
await responsive({ browser });
await perf({ browser });
problems.push(...axeFindings.values());
console.log(`axe: ${axeFindings.size} serious or critical finding(s)`);
await browser.close();
server.close();
fs.writeFileSync(path.join(hoverOut, "pairs.json"), JSON.stringify(hoverPairs));

for (const file of shots) console.log(file);
if (problems.length) {
  console.log([...new Set(problems)].join("\n"));
  process.exit(1);
}
console.log("No layout problems found in " + shots.length + " screenshots.");
