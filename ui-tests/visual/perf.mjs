// Large-library performance: 5,000 games and 50 collections against time budgets.
import { base, games, log, long, mock, problems, replies, run } from "./harness.mjs";

export default async function ({ browser }) {
const PERF_GAMES = 5000;
const many = Array.from({ length: PERF_GAMES }, (_, index) => ({
  name: "Fake game " + String(index).padStart(4, "0"),
  ...(index % 3 ? { app_id: 5000 + index } : { shortcut_id: 9000 + index, target: "D:\\Games\\Fake" + index + "\\game.exe" }),
  vibepollo: index % 4 ? "synced" : null,
  deck: index % 5 === 0,
}));
const manyCollections = Array.from({ length: 50 }, (_, index) => ({ id: "fit-c-perf-" + index, name: "Collection " + index, games: many.filter((_, game) => game % 50 === index).slice(0, 80).map((game) => (game.app_id != null ? "app:" + game.app_id : game.target)), syncPc: false, syncDeck: index % 2 === 0 }));
const perfMock = mock.replace(JSON.stringify(replies), JSON.stringify({ ...replies, library_snapshot: { ...replies.library_snapshot, games: many, log: [] }, collections_view: { collections: manyCollections } }));
const perfPage = await browser.newPage({ viewport: { width: 1280, height: 800 } });
perfPage.on("pageerror", (error) => problems.push(`perf: page error ${error.message}`));
await perfPage.addInitScript(perfMock);
const loadStart = Date.now();
await perfPage.goto(base);
await perfPage.waitForSelector("#shelves .tile", { timeout: 20000 });
const firstCovers = Date.now() - loadStart;
const domTiles = await perfPage.evaluate(() => document.querySelectorAll("#shelves .tile").length);
const timings = await perfPage.evaluate(async () => {
  const frame = () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const median = (values) => values.sort((a, b) => a - b)[Math.floor(values.length / 2)];
  const measure = async (action) => {
    const runs = [];
    for (let run = 0; run < 7; run++) {
      await frame();
      const start = performance.now();
      await action(run);
      await frame();
      runs.push(performance.now() - start);
    }
    return Math.round(median(runs) * 10) / 10;
  };
  const delta = window.__fitEvents["fit://delta"];
  let seq = 100;
  const idle = await measure(() => {});
  const net = async (action) => Math.max(0, Math.round(((await measure(action)) - idle) * 10) / 10);
  return {
    "grid arrow": await net(() => {
      const tile = document.querySelector("#shelves .tile");
      tile.focus();
      tile.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    }),
    "game update": await net((run) => delta({ payload: { seq: ++seq, upsert: [{ name: "Fake game 001 " + run, app_id: 5001, vibepollo: run % 2 ? "added" : "synced" }] } })),
    "new activity": await net((run) => delta({ payload: { seq: ++seq, append: [{ kind: "ok", message: "Pushed " + run, time: Math.floor(Date.now() / 1000), detail: "" }] } })),
    "sidebar filter": await net((run) => {
      document.querySelectorAll("#game-index .nav-row")[run % 2 ? 1 : 0].click();
    }),
    "search typing": await net((run) => {
      const box = document.getElementById("home-search");
      box.value = run % 2 ? "Fake game 1" : "";
      box.dispatchEvent(new Event("input"));
    }),

    "search one key": await net((run) => {
      const box = document.getElementById("home-search");
      box.value = run % 2 ? "Fake game 12" : "Fake game 1";
      box.dispatchEvent(new Event("input"));
    }),
    "open a game": await net(async (run) => {
      (await import("./library.js")).showGrid();
      document.querySelectorAll("#shelves .tile")[run].click();
    }),
  };
});


const scrolling = await perfPage.evaluate(async () => {
  (await import("./library.js")).showGrid();
  const box = document.getElementById("home-search");
  box.value = "";
  box.dispatchEvent(new Event("input"));
  await new Promise((resolve) => setTimeout(resolve, 300));
  let scroller = document.getElementById("shelves");
  while (scroller && !(scroller.scrollHeight > scroller.clientHeight + 200 && /auto|scroll/.test(getComputedStyle(scroller).overflowY))) scroller = scroller.parentElement;
  scroller ||= document.scrollingElement;
  const long = [];
  const observer = new PerformanceObserver((list) => long.push(...list.getEntries().map((entry) => entry.duration)));
  try { observer.observe({ type: "longtask", buffered: false }); } catch {}
  let frames = 0;
  const start = performance.now();
  await new Promise((resolve) => {
    const step = () => {
      frames++;
      scroller.scrollTop += 120;
      if (performance.now() - start < 2000) requestAnimationFrame(step); else resolve();
    };
    requestAnimationFrame(step);
  });
  observer.disconnect();
  return { fps: Math.round((frames * 1000) / (performance.now() - start)), longest: Math.round(Math.max(0, ...long)), longTasks: long.length, height: scroller.scrollHeight };
});
await perfPage.close();
console.log(`perf (${PERF_GAMES} games, 50 collections) first covers: ${firstCovers} ms, tiles in the DOM: ${domTiles}`);
console.log(`perf (${PERF_GAMES} games) scrolling: ${scrolling.fps} fps, ${scrolling.longTasks} long task(s), longest ${scrolling.longest} ms, height ${scrolling.height}`);
const BUDGETS = { "grid arrow": 35, "search one key": 50, "search typing": 50, "game update": 50, "new activity": 50, "sidebar filter": 100, "open a game": 100 };
const slack = process.env.CI ? 3 : 1;
for (const [name, ms] of Object.entries(timings)) {
  console.log(`perf (${PERF_GAMES} games) ${name}: ${ms} ms of work (two-frame wait removed)`);
  const limit = (BUDGETS[name] || 100) * slack;
  if (ms > limit) problems.push(`perf: ${name} took ${ms} ms with ${PERF_GAMES} games (limit ${limit} ms)`);
}
if (firstCovers > 1000 * slack) problems.push(`perf: first covers took ${firstCovers} ms (limit ${1000 * slack} ms)`);
if (scrolling.longest > 100 * slack) problems.push(`perf: a ${scrolling.longest} ms long task while scrolling (limit ${100 * slack} ms)`);
}
