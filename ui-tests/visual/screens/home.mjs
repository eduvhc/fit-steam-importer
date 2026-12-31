// Screenshots and checks: home. Runs in order on one page per window size (see shots.mjs).
import path from "node:path";
import { audit, checkLayout, games, hoverOut, hoverPairs, out, problems, run } from "../harness.mjs";

export default async function ({ page, snap, width, height }) {
  await snap("home");
  // Hover audit: every title-bar button and a cover keep their box, stay inside it, don't touch neighbours,
  // animate briefly and only tint.
  {
    const targets = await page.evaluate(() => {
      const list = [...document.querySelectorAll(".titlebar button, .titlebar .kbd-hint")].filter((node) => node.offsetParent && node.getBoundingClientRect().width > 0);
      const card = document.querySelector("#shelves .tile");
      if (card) list.push(card);
      return list.map((node, index) => { node.dataset.hoverAudit = index; return index; });
    });
    for (const index of targets) {
      const selector = `[data-hover-audit="${index}"]`;
      const measure = () => page.evaluate((selector) => {
        const node = document.querySelector(selector);
        const box = node.getBoundingClientRect();
        const style = getComputedStyle(node);
        const kids = [...node.querySelectorAll("*:not(.sr-only)")].filter((kid) => kid.getBoundingClientRect().width > 0).map((kid) => Object.assign(kid.getBoundingClientRect().toJSON(), { name: kid.className }));
        const pseudo = ["::before", "::after"].map((name) => getComputedStyle(node, name)).filter((p) => p.content !== "none" && p.position === "absolute").map((p) => [parseFloat(p.top), parseFloat(p.right), parseFloat(p.width), parseFloat(p.height)]);
        const parent = node.parentElement;
        const neighbours = [...parent.children].filter((other) => other !== node && other.offsetParent && !other.matches(".titlebar-fill, [data-tauri-drag-region]")).map((other) => other.getBoundingClientRect()).filter((rect) => rect.width > 0);
        const layers = [];
        for (let up = node; up; up = up.parentElement) {
          const value = (getComputedStyle(up).backgroundColor.match(/[\d.]+/g) || []).map(Number);
          const alpha = value.length > 3 ? value[3] : value.length ? 1 : 0;
          if (alpha > 0) layers.push([...value.slice(0, 3), alpha]);
          if (alpha >= 1) break;
        }
        let mix = [23, 26, 33];
        for (const [r, g, b, a] of layers.reverse()) mix = [r, g, b].map((v, i) => v * a + mix[i] * (1 - a));
        const bg = `rgb(${mix.map(Math.round).join(", ")})`;
        return {
          name: node.id || node.className, box: [box.x, box.y, box.width, box.height], color: style.color, bg, own: style.backgroundColor,
          transition: style.transitionDuration.split(",").map((value) => parseFloat(value) * (value.includes("ms") ? 1 : 1000)),
          transform: style.transform,
          // Covers lift and scale by 4 % on hover (transform only), so allow that much overhang on tiles.
          outside: kids.filter((kid) => { const give = node.matches(".tile") ? Math.max(box.width, box.height) * 0.03 + 5 : 0.5; return kid.left < box.left - give || kid.right > box.right + give || kid.top < box.top - give || kid.bottom > box.bottom + give; }).map((kid) => kid.name).concat(pseudo.filter(([top, right, w, h]) => top < 0 || right < 0 || w > box.width || h > box.height).map(() => "pseudo")),
          overlap: neighbours.filter((rect) => rect.left < box.right - 0.5 && rect.right > box.left + 0.5 && rect.top < box.bottom - 0.5 && rect.bottom > box.top + 0.5).length,
        };
      }, selector);
      await page.mouse.move(0, 0);
      await page.waitForTimeout(220);
      const before = await measure();
      const handle = await page.$(selector);
      const clip = (box) => ({ x: Math.max(0, box[0] - 8), y: Math.max(0, box[1] - 8), width: box[2] + 16, height: box[3] + 16 });
      if (width === 1280) await page.screenshot({ path: path.join(hoverOut, `${index}-normal.png`), clip: clip(before.box) });
      await handle.hover();
      await page.waitForTimeout(260);
      const after = await measure();
      if (width === 1280) { await page.screenshot({ path: path.join(hoverOut, `${index}-hover.png`), clip: clip(after.box) }); hoverPairs.push([index, before.name]); }
      const where = `${width}x${height} hover ${before.name}`;
      if (before.box[2] !== after.box[2] || before.box[3] !== after.box[3] || (!/tile/.test(before.name) && (before.box[0] !== after.box[0] || before.box[1] !== after.box[1]))) problems.push(`${where}: size or place changed ${JSON.stringify([before.box, after.box])}`);
      if (after.outside.length) problems.push(`${where}: ${after.outside.join(", ")} spill out of the hover box`);
      if (after.overlap && !/tile/.test(before.name)) problems.push(`${where}: overlaps a neighbour`);
      const longest = Math.max(...after.transition);
      if (!/tile/.test(before.name) && (longest < 80 || longest > 400)) problems.push(`${where}: transition ${longest} ms`);
      const rgb = (text) => (text.match(/[\d.]+/g) || [0, 0, 0]).slice(0, 3).map(Number);
      const lum = (c) => { const [r, g, b] = c.map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
      const contrast = (a, b) => { const [x, y] = [lum(rgb(a)), lum(rgb(b))].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
      const hue = (c) => { const [r, g, b] = rgb(c).map((v) => v / 255); const max = Math.max(r, g, b), min = Math.min(r, g, b); if (max - min < 0.15) return null; const d = max - min; return ((max === r ? (g - b) / d : max === g ? 2 + (b - r) / d : 4 + (r - g) / d) * 60 + 360) % 360; };
      if (!/tile/.test(before.name) && contrast(after.color, after.bg) < 3) problems.push(`${where}: icon contrast ${contrast(after.color, after.bg).toFixed(2)} on hover`);
      const [h1, h2] = [hue(before.own), hue(after.own)];
      if (h1 != null && h2 != null && Math.min(Math.abs(h1 - h2), 360 - Math.abs(h1 - h2)) > 40) problems.push(`${where}: hover changes hue family`);
    }
    await page.mouse.move(0, 0);
  }
  const fill = () => {
    const shelves = document.getElementById("shelves");
    const grid = shelves.querySelector(".grid");
    const tiles = [...grid.querySelectorAll(".tile")];
    const style = getComputedStyle(shelves);
    const box = shelves.getBoundingClientRect();
    const left = box.left + parseFloat(style.paddingLeft) + parseFloat(style.borderLeftWidth);
    const right = box.left + shelves.clientWidth - parseFloat(style.paddingRight);
    const top = tiles[0].getBoundingClientRect().top;
    const row = tiles.filter((tile) => Math.abs(tile.getBoundingClientRect().top - top) < 1);
    const first = row[0].getBoundingClientRect();
    const last = row.at(-1).getBoundingClientRect();
    const art = row[0].querySelector(".art").getBoundingClientRect();
    return { columns: row.length, leftGap: +(first.left - left).toFixed(1), rightGap: +(right - last.right).toFixed(1), padLeft: parseFloat(style.paddingLeft), padRight: parseFloat(style.paddingRight), cover: Math.round(art.width), ratio: +(art.height / art.width).toFixed(2) };
  };
  const checkFill = async (label) => {
    const result = await page.evaluate(fill);
    if (Math.abs(result.leftGap) > 1 || Math.abs(result.rightGap) > 1 || Math.abs(result.ratio - 1.5) > 0.02 || result.cover < 100 || result.cover > 560) problems.push(`${label} cover row does not run edge to edge: ${JSON.stringify(result)}`);
  };
  await checkFill(`${width}x${height}`);
  if (width === 1280) {
    for (const narrow of [1000, 1111, 1366, 1500]) {
      await page.setViewportSize({ width: narrow, height });
      await page.waitForTimeout(150);
      await checkFill(`resized to ${narrow}x${height}`);
    }
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(150);
  }
  for (const cover of [100, 150, 260]) {
    await page.evaluate((cover) => document.documentElement.style.setProperty("--cover", cover + "px"), cover);
    await page.waitForTimeout(100);
    await checkFill(`${width}x${height} cover ${cover}`);
    for (const tile of (await page.locator("#shelves .tile").all()).slice(0, 6)) {
      await tile.hover();
      await page.waitForTimeout(260);
      problems.push(...(await page.evaluate(checkLayout)).map((item) => `${width}x${height} cover ${cover} hover: ${item}`));
    }
    await page.mouse.move(0, 0);
  }
  await page.evaluate(() => document.documentElement.style.setProperty("--cover", "150px"));
  const home = await page.evaluate(() => [!!document.querySelector(".top-nav, #page-activity, .home-section, #game-index .index-row"), document.getElementById("attention-text").textContent, !document.getElementById("attention-banner").hidden]);
  if (home[0] || !home[2] || !/need/.test(home[1])) problems.push(`${width}x${height} home should be one grid with a slim attention banner: ${JSON.stringify(home)}`);
  const bar = await page.evaluate(() => {
    const titlebar = document.querySelector(".titlebar").getBoundingClientRect();
    const inBar = (id) => document.getElementById(id).closest(".titlebar") !== null;
    const shown = (id) => document.getElementById(id).getClientRects().length > 0;
    const firstTile = document.querySelector(".library-tools").getBoundingClientRect();
    return { height: Math.round(titlebar.height), tools: ["collapse", "home-search"].every(inBar) && ["open-events", "open-settings"].every((id) => document.getElementById(id).closest("#sidebar-tools")) && !document.querySelector("#home-filter-select, #all-actions, #edit-collection, .titlebar .more-dots"), search: shown("home-search"), compact: shown("search-compact"), gap: Math.round(firstTile.top - titlebar.bottom), strip: !!document.querySelector(".sidebar-head, #home-head") };
  });
  if (bar.height !== 52 || !bar.tools || bar.strip || bar.gap > 24 || bar.search === bar.compact || (width < 700) !== bar.compact) problems.push(`${width}x${height} title bar toolbar: ${JSON.stringify(bar)}`);
  const aligned = async (label) => {
    const edges = await page.evaluate(() => {
      const left = (selector) => document.querySelector(selector)?.getBoundingClientRect().left;
      return { search: left(".title-search"), cover: left("#shelves .tile"), heading: left("#scope-name"), strip: document.querySelector(".library-tools").getBoundingClientRect().right, banner: document.querySelector("#attention-banner:not([hidden])")?.getBoundingClientRect() };
    });
    if (Math.abs(edges.search - edges.cover) > 1 || Math.abs(edges.heading - edges.cover) > 1 || (edges.banner && (edges.banner.left < edges.cover - 1 || edges.banner.right > edges.strip + 1))) problems.push(`${width}x${height} ${label}: search ${edges.search} is not aligned with the first cover ${edges.cover} (heading ${edges.heading})`);
  };
  await aligned("sidebar shown");
  await page.click("#collapse");
  await page.waitForTimeout(100);
  if (await page.evaluate(() => document.getElementById("sidebar").getClientRects().length > 0)) problems.push(`${width}x${height} the sidebar toggle did not hide the sidebar`);
  await aligned("sidebar hidden");
  for (const id of ["open-events", "open-settings"]) if (!(await page.locator("#compact-tools #" + id).isVisible())) problems.push("Missing compact action " + id);
  await snap("sidebar-hidden");
  await page.click("#collapse");
  await page.click(width < 700 ? "#search-compact" : "#open-palette");
  await page.waitForTimeout(150);
  if (!(await page.evaluate(() => document.querySelector("dialog.palette, #palette-dialog")?.open))) problems.push(`${width}x${height} the search's Ctrl K button did not open the palette`);
  await page.keyboard.press("Escape");
  if (width === 1280)
    console.log("main screen at 1280x800: " + JSON.stringify(await page.evaluate(() => {
      const visible = (node) => {
        const box = node.getBoundingClientRect();
        return box.width > 0 && box.height > 0 && box.bottom > 0 && box.top < innerHeight && !node.closest("dialog:not([open]), [hidden]");
      };
      const all = [...document.querySelectorAll("button, input, select, summary")].filter(visible);
      const games = all.filter((node) => node.matches(".tile")).length;
      return { controls: all.length - games, gameButtons: games, badges: [...document.querySelectorAll(".cover-badge")].filter(visible).length };
    })));

  await page.fill("#home-search", "hades");
  await page.waitForTimeout(100);
  const searched = await page.evaluate(() => [...document.querySelectorAll("#shelves .tile")].map((tile) => tile.dataset.key));
  if (searched.length !== 1) problems.push(`${width}x${height} search did not narrow the grid: ${searched.length}`);
  await page.press("#home-search", "Enter");
  await page.waitForTimeout(100);
  if (await page.evaluate(() => document.getElementById("game-view").hidden || !/Hades/.test(document.querySelector("#game-view h1, #game-view .hero")?.textContent || ""))) problems.push(`${width}x${height} Enter in search did not open the first match`);
  await page.locator("#home-search").selectText();
  await page.keyboard.type("portal");
  if (!await page.locator("#home-search:focus").count() || await page.inputValue("#home-search") !== "portal") problems.push("typing from a game lost search focus");
  await page.waitForTimeout(100);
  if (await page.evaluate(() => document.getElementById("grid-view").hidden)) problems.push(`${width}x${height} typing in search on a game page did not return to the grid`);
  await page.press("#home-search", "Escape");
  if (await page.evaluate(() => document.getElementById("home-search").value !== "" || document.querySelectorAll("#shelves .tile").length < 5)) problems.push(`${width}x${height} Esc did not clear the search`);
  await page.evaluate(() => document.getElementById("home-search").blur());

  const tile = page.locator("#shelves .tile").filter({ hasText: "Extraordinarily" }).first();
  await tile.scrollIntoViewIfNeeded();
  await tile.hover();
  await snap("hover", 400);

  await tile.click();
  await page.mouse.move(0, 0);
}
