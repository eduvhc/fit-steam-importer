// Alignment audit: every Settings page keeps one content column. Blocks share left and right edges,
// right-side controls share one right edge, and inputs and buttons in rows share a height.
import { base, mock, problems } from "../harness.mjs";

export function measure() {
  const found = [];
  const visible = (node) => { const box = node.getBoundingClientRect(); return box.width > 0 && box.height > 0 && getComputedStyle(node).visibility !== "hidden"; };
  const panel = [...document.querySelectorAll(".settings-panel")].find((node) => !node.hidden);
  if (!panel) return found;
  const name = panel.dataset.panel;
  const column = panel.getBoundingClientRect();
  const blocks = [...panel.querySelectorAll(":scope > *, :scope > .settings-group > *, :scope > details > *:not(summary)")].filter((node) => visible(node) && !node.matches("h3, h4, .panel-intro, .settings-group, details, summary, .sr-only, script, template"));
  for (const block of blocks) {
    const box = block.getBoundingClientRect();
    if (Math.abs(box.left - column.left) > 1 || Math.abs(box.right - column.right) > 1)
      found.push(`${name}: ${block.id || block.className || block.tagName} spans ${Math.round(box.left)}-${Math.round(box.right)}, column ${Math.round(column.left)}-${Math.round(column.right)}`);
  }
  const rows = [...panel.querySelectorAll(".setting")].filter(visible);
  const ends = [];
  const heights = [];
  for (const row of rows) {
    const controls = [...row.querySelectorAll(":scope > input:not([type=checkbox]):not([type=range]), :scope > select, :scope > button, :scope > .switch, :scope > .setting-control, :scope > div > button, :scope > div > input")].filter(visible);
    const last = controls.at(-1);
    if (!last) continue;
    ends.push([Math.round(last.getBoundingClientRect().right), row.querySelector(".setting-name")?.textContent.trim()]);
    for (const control of controls) if (control.matches("input, select, button:not(.icon-button):not(.link-button)")) heights.push([Math.round(control.getBoundingClientRect().height), row.querySelector(".setting-name")?.textContent.trim() + " " + control.tagName]);
  }
  const edge = Math.max(...ends.map(([right]) => right));
  for (const [right, label] of ends) if (Math.abs(right - edge) > 1) found.push(`${name}: control of "${label}" ends at ${right}, others at ${edge}`);
  const height = heights.length ? heights.map(([value]) => value).sort((a, b) => b - a)[0] : 0;
  for (const [value, label] of heights) if (Math.abs(value - height) > 1) found.push(`${name}: "${label}" is ${value}px tall, controls are ${height}px`);
  return found;
}

export default async function ({ browser }) {
  for (const [width, height] of [[900, 700], [1280, 800], [1920, 1080]]) {
    const page = await browser.newPage({ viewport: { width, height } });
    await page.addInitScript(mock);
    await page.goto(base);
    await page.waitForSelector("#shelves .tile");
    for (const panel of ["overview", "library", "streaming", "deck", "about"]) {
      await page.evaluate((panel) => import("./settings.js").then((module) => module.openSettings(panel)), panel);
      await page.waitForTimeout(250);
      for (const open of [false, true]) {
        await page.evaluate((open) => document.querySelectorAll(".settings-panel:not([hidden]) details").forEach((node) => { node.open = open; }), open);
        problems.push(...(await page.evaluate(measure)).map((item) => `${width}x${height} alignment ${item}${open ? " (Advanced open)" : ""}`));
      }
    }
    await page.close();
  }
}
