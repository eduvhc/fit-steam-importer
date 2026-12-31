import { base, checkLayout, mock, problems } from "../harness.mjs";

export default async function ({ browser }) {
  const page = await browser.newPage({ viewport: { width: 550, height: 560 }, colorScheme: "dark", reducedMotion: "no-preference" });
  page.on("pageerror", (e) => problems.push("responsive: " + e.message));
  await page.addInitScript(mock);
  await page.goto(base);
  await page.waitForSelector("#shelves .tile");
  const check = (ok, message) => { if (!ok) problems.push("responsive: " + message); };
  const sidebar = page.locator("#sidebar");
  const width = () => page.locator("main").evaluate((el) => el.clientWidth);
  const before = await width();
  check(!await sidebar.isVisible(), "sidebar took space at launch");
  await page.click("#collapse");
  check(await sidebar.isVisible() && await width() === before, "drawer resized the library");
  await page.keyboard.press("Escape");
  check(!await sidebar.isVisible() && await page.locator("#collapse:focus").count(), "Escape lost drawer focus");
  await page.click("#collapse");
  await page.click(".nav-home");
  check(!await sidebar.isVisible(), "drawer stayed open after navigation");

  const tile = page.locator("#shelves .tile").first();
  for (const colorScheme of ["dark", "light"]) {
    await page.emulateMedia({ colorScheme });
    await tile.click();
    await page.click("#back-to-grid");
    check(await tile.evaluate((el) => el.matches(":focus") && !el.matches(":focus-visible") &&
      getComputedStyle(el.querySelector(".art")).outlineStyle === "none"), colorScheme + " pointer left a cover ring");
    await page.keyboard.press("ArrowRight");
    check(await page.locator(".grid .tile").nth(1).evaluate((el) => {
      const ring = getComputedStyle(el.querySelector(".art"), "::after");
      return el.matches(":focus-visible") && parseFloat(ring.top) > 0 && parseFloat(ring.borderWidth) >= 2;
    }), colorScheme + " missing inset cover focus");
    await page.keyboard.press("ArrowDown");
    check(await page.evaluate(() => {
      const tiles = document.querySelectorAll(".grid .tile");
      const current = document.activeElement.getBoundingClientRect();
      const previous = tiles[1].getBoundingClientRect();
      return current.top > previous.top && Math.abs(current.left - previous.left) < 1;
    }), "Down missed its column");
    await page.click("[data-view=list]");
    await tile.focus();
    await page.keyboard.press("ArrowDown");
    check(await page.locator(".grid .tile").nth(1).evaluate((el) => el.matches(":focus-visible") &&
      parseFloat(getComputedStyle(el).outlineOffset) <= -2), "list row focus");
    await page.click("[data-view=grid]");
  }

  const motion = () => page.evaluate(() => {
    for (const view of ["list", "grid", "list", "grid"]) document.querySelector("[data-view=" + view + "]").click();
    return document.querySelector("main").getAnimations().filter((a) => a.playState === "running").length;
  });
  check(await motion() === 1, "rapid navigation stacked animations");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  check(await motion() === 0, "reduced motion still animates");

  for (const [w, h] of [[360, 640], [480, 380], [550, 560], [640, 400], [760, 590], [761, 590], [920, 600], [1280, 800]]) {
    await page.setViewportSize({ width: w, height: h });
    await page.waitForFunction((compact) => document.body.classList.contains("collapsed") === compact, w <= 760);
    const inspect = async (label) => {
      const issues = await page.evaluate(checkLayout);
      const overflow = await page.evaluate(() => [...document.querySelectorAll(
        ".titlebar, main, .library-tools, .settings-nav, .settings-body, .settings-panel, .setting, .game-tabs, #game-files"
      )].filter((el) => el.clientWidth && el.scrollWidth > el.clientWidth + 2).map((el) => el.id || el.className));
      for (const issue of issues.concat(overflow)) problems.push(w + "x" + h + " " + label + ": " + issue);
    };
    await inspect("library");
    await tile.click();
    await inspect("game");
    await page.click("#tab-files");
    await inspect("files");
    await page.click("#open-settings");
    for (const panel of ["overview", "library", "streaming", "deck", "about"]) {
      await page.click(".settings-nav [data-panel=" + panel + "]");
      await page.evaluate(() => document.querySelectorAll(".settings-panel:not([hidden]) details").forEach((el) => el.open = true));
      await inspect(panel);
    }
    await page.keyboard.press("Escape");
    await page.click("#back-to-grid");
  }
  await page.click("#collapse");
  await page.setViewportSize({ width: 550, height: 560 });
  await page.click("#collapse");
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.waitForFunction(() => !document.body.classList.contains("drawer-open"));
  check(!await sidebar.isVisible(), "resizing lost desktop preference");
  await page.close();
}
