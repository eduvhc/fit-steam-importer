// Chaos run for Send to Deck against a real Steam Deck. Not part of the suite: it changes files on the Deck.
// It breaks a game's copy in every way we know (deleted, truncated and silently damaged files, junk, a dropped
// link, a power-cut part, Stop, the game running, two runs at once, Fit closing mid-copy) and checks that Fit
// notices, repairs, and ends with every file matching the PC by SHA-256.
//
//   1. Send a game from the games folder to the Deck once with Fit.
//   2. Start Fit with a CDP port and automatic updates off: scripts\deck-chaos.ps1 does both, then runs this.
//   3. node scripts/deck-chaos.mjs "D:\Games\Some Game" [words to pick scenarios]
import { chromium } from "playwright";
import { spawnSync, execSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, statSync, readdirSync } from "node:fs";
import { join, basename, relative } from "node:path";
import { crc32 } from "node:zlib";

const DATA = join(process.env.LOCALAPPDATA, "local.fit.steamimporter");
const settings = JSON.parse(readFileSync(join(DATA, "settings.json"), "utf8"));
const HOST = settings.deckUser + "@" + settings.deckHost;
const KH = join(DATA, "deck_known_hosts");
const PC = process.argv[2]?.replace(/[\\/]+$/, "");
if (!PC) throw new Error('Pass the game folder, for example: node scripts/deck-chaos.mjs "D:\\Games\\Hades"');
const NAME = basename(PC);
const only = process.argv.slice(3);
const results = [];

function ssh(script) {
  const run = spawnSync("C:/Windows/System32/OpenSSH/ssh.exe", ["-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "-o", "UserKnownHostsFile=" + KH, HOST, script], { encoding: "utf8", maxBuffer: 1 << 26 });
  if (run.status !== 0) throw new Error("ssh: " + run.stderr.trim());
  return run.stdout;
}
const q = (rel) => "'" + rel.replace(/'/g, "'\\''") + "'";
const D = 'd="$HOME/Games/Fit/"' + q(NAME) + '; cd "$d" && ';

let browser, page;
async function connect() {
  for (let i = 0; i < 30; i++) {
    try {
      browser = await chromium.connectOverCDP("http://127.0.0.1:9333", { timeout: 5000 });
      page = browser.contexts()[0].pages()[0];
      await page.evaluate(() => window.__TAURI__.core.invoke("settings_get"));
      return;
    } catch {
      await new Promise((r) => setTimeout(r, 1000));
    }
  }
  throw new Error("Fit's CDP port did not answer");
}
const inv = (c, a) => page.evaluate(([c, a]) => Promise.race([window.__TAURI__.core.invoke(c, a).then((r) => ({ ok: r }), (e) => ({ err: e?.message || String(e) })), new Promise((r) => setTimeout(() => r({ err: "timeout" }), 60000))]), [c, a]);
let KEY;
const copy = async () => (await inv("library_snapshot")).ok?.games.find((g) => g.folder === PC)?.deck_copy;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function check() {
  await inv("deck_copy_check");
  return copy();
}

/** Sends and follows the copy. `during(state)` may act mid-way and return "stop" to end following. */
async function send(during) {
  const started = await inv("deck_copy_send", { key: KEY });
  if (started.err) return { error: started.err };
  let toSend = 0;
  for (let i = 0; i < 1800; i++) {
    const c = await copy();
    if (c?.state === "copying" && c.done) toSend = Math.max(toSend, c.pending);
    if (during && c?.state === "copying" && (await during(c)) === "stop") return { state: c, toSend, stoppedFollowing: true };
    if (c && c.state !== "copying") return { state: c, toSend };
    await sleep(500);
  }
  return { error: "never finished" };
}

function localFiles() {
  const out = [];
  const walk = (dir) => {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      const p = join(dir, e.name);
      if (e.isDirectory()) walk(p);
      else if (e.isFile()) out.push({ rel: p.slice(PC.length + 1).replaceAll("\\", "/"), size: statSync(p).size });
    }
  };
  walk(PC);
  return out;
}
const sha = (rel) => createHash("sha256").update(readFileSync(join(PC, rel))).digest("hex");
function verify(rels) {
  const files = localFiles();
  const bytes = files.reduce((a, f) => a + f.size, 0);
  const [count, size, parts, extra] = ssh(D + 'echo $(find . -type f ! -name "*.fit-part" | wc -l) $(find . -type f ! -name "*.fit-part" -printf "%s\\n" | awk "{s+=\\$1} END {print s+0}") $(find . -name "*.fit-part" | wc -l) $(find . -type f | wc -l)').trim().split(/\s+/).map(Number);
  const problems = [];
  if (count !== files.length) problems.push(`files ${count} on the Deck vs ${files.length} on the PC`);
  if (size !== bytes) problems.push(`bytes ${size} vs ${bytes}`);
  if (parts) problems.push(`${parts} part file(s) left`);
  if (rels?.length) {
    const remote = Object.fromEntries(ssh(D + "sha256sum " + rels.map(q).join(" ")).trim().split("\n").map((l) => [l.slice(66), l.slice(0, 64)]));
    for (const rel of rels) if (remote[rel] !== sha(rel)) problems.push(`${rel} differs (sha256)`);
  }
  return problems;
}

async function scenario(name, fn) {
  if (only.length && !only.some((o) => name.toLowerCase().includes(o))) return;
  const t0 = Date.now();
  process.stdout.write(`\n## ${name}\n`);
  try {
    const notes = await fn();
    results.push({ name, ok: true, notes, s: Math.round((Date.now() - t0) / 1000) });
    console.log("PASS", notes || "");
  } catch (error) {
    results.push({ name, ok: false, notes: String(error.message || error), s: Math.round((Date.now() - t0) / 1000) });
    console.log("FAIL", error.message || error);
  }
}
const expect = (cond, message) => {
  if (!cond) throw new Error(message);
};
const MB = 1048576;

await connect();
const GAME = (await inv("library_snapshot")).ok.games.find((g) => g.folder === PC);
if (!GAME?.target) throw new Error(`Fit has no game in ${PC}`);
KEY = GAME.target;
const files = localFiles().sort((a, b) => b.size - a.size);
const huge = files[0].rel; // ~654 MB
const big = files[1].rel; // ~254 MB
const small = files.find((f) => f.size > 50000 && f.size < 500000).rel;
const medium = files.find((f) => f.size > 2 * MB && f.size < 20 * MB).rel;
const home = ssh("printf %s \"$HOME\"");
const exe = relative(PC, GAME.target).replaceAll("\\", "/");
const appid = (crc32(`"${home}/Games/Fit/${NAME}/${exe}"${GAME.name}`) | 0x80000000) >>> 0;
console.log({ huge, big, small, medium, appid });

await scenario("Baseline: the copy is in step", async () => {
  await send();
  const c = await check();
  expect(c?.state === "synced", "state " + JSON.stringify(c));
  const p = verify([]);
  expect(!p.length, p.join("; "));
});

await scenario("A file deleted on the Deck is sent again, and only that file", async () => {
  ssh(D + "rm -f " + q(small));
  const c = await check();
  expect(c.state === "outdated", "after the delete the state is " + c.state);
  const size = statSync(join(PC, small)).size;
  expect(c.pending === size, `pending ${c.pending}, expected ${size}`);
  const r = await send();
  expect(r.state?.state === "synced", JSON.stringify(r));
  const p = verify([small]);
  expect(!p.length, p.join("; "));
  return `resent ${size} bytes`;
});

await scenario("A file truncated on the Deck is noticed and replaced", async () => {
  ssh(D + "truncate -s 1000 " + q(medium));
  expect((await check()).state === "outdated", "truncation not noticed");
  const r = await send();
  expect(r.state?.state === "synced", JSON.stringify(r));
  const p = verify([medium]);
  expect(!p.length, p.join("; "));
});

await scenario("Junk files and a stale part on the Deck are cleaned up", async () => {
  ssh(D + "echo junk > junk.txt && mkdir -p extra/dir && head -c 5000 /dev/urandom > extra/dir/stale.bin.fit-part");
  expect((await check()).state === "outdated", "junk not noticed");
  const r = await send();
  expect(r.state?.state === "synced", JSON.stringify(r));
  const left = ssh(D + "ls junk.txt extra 2>/dev/null | wc -l").trim();
  expect(left === "0", "junk left on the Deck");
  const p = verify([]);
  expect(!p.length, p.join("; "));
});

await scenario("Link dropped mid file (ssh killed), then the part's tail zeroed like a power cut: resumes and repairs", async () => {
  ssh(D + "rm -f " + q(huge));
  const r = await send(async (c) => {
    if (c.done > 200 * MB) {
      // Only Fit's own ssh, never other ssh sessions on this PC.
      execSync(`pwsh -NoProfile -Command "$fit = (Get-Process 'Fit Steam Importer').Id; Get-CimInstance Win32_Process -Filter \\"Name='ssh.exe'\\" | Where-Object { $_.ParentProcessId -in $fit } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }"`, { stdio: "ignore" });
      return "stop";
    }
  });
  await sleep(4000);
  const after = await copy();
  expect(["failed", "outdated"].includes(after.state), "after the drop the state is " + after.state);
  const part = Number(ssh(D + "stat -c %s " + q(huge + ".fit-part") + " 2>/dev/null || echo 0").trim());
  expect(part > 100 * MB, "no part kept on the Deck (" + part + ")");
  ssh(D + `dd if=/dev/zero of=${q(huge + ".fit-part")} bs=1M seek=${Math.floor(part / MB) - 20} count=20 conv=notrunc status=none`);
  const again = await send();
  expect(again.state?.state === "synced", JSON.stringify(again));
  const size = statSync(join(PC, huge)).size;
  expect(again.toSend < size - 50 * MB, `resent ${again.toSend} of ${size}: the part was not reused`);
  const p = verify([huge]);
  expect(!p.length, p.join("; "));
  return `state after drop: ${after.state} (${after.note}); part ${Math.round(part / MB)} MB kept, resent ${Math.round(again.toSend / MB)} of ${Math.round(size / MB)} MB, sha256 matches`;
});

await scenario("Stop mid file keeps the part and the next send continues", async () => {
  ssh(D + "rm -f " + q(big));
  await send(async (c) => {
    if (c.done > 80 * MB) {
      await inv("deck_cancel");
      return "stop";
    }
  });
  await sleep(3000);
  const after = await copy();
  expect(after.state === "outdated", "after Stop the state is " + after.state + " " + after.note);
  const again = await send();
  expect(again.state?.state === "synced", JSON.stringify(again));
  expect(again.toSend < statSync(join(PC, big)).size - 10 * MB, "Stop lost what was sent");
  const p = verify([big]);
  expect(!p.length, p.join("; "));
  return after.note;
});

await scenario("While the game runs on the Deck, the copy waits and changes nothing", async () => {
  ssh(D + "rm -f " + q(small) + `; systemd-run --user --unit=fit-fake-game-$RANDOM bash -c 'exec -a "reaper SteamLaunch AppId=${appid} -- fake" sleep 120' >/dev/null 2>&1`);
  await sleep(1000);
  const r = await send();
  expect(r.state?.state === "waiting", "state " + JSON.stringify(r.state));
  const there = ssh(D + "[ -e " + q(small) + " ] && echo yes || echo no").trim();
  expect(there === "no", "the copy wrote while the game was running");
  ssh(`pkill -f '^reaper SteamLaunch AppId=${appid} ' || true`);
  const again = await send();
  expect(again.state?.state === "synced", JSON.stringify(again));
  return r.state.note;
});

await scenario("Two things at once: a second send and a Deck sync are refused while copying", async () => {
  ssh(D + "rm -f " + q(big));
  let second, sync;
  const r = await send(async (c) => {
    if (c.done > 20 * MB && !second) {
      second = await inv("deck_copy_send", { key: KEY });
      sync = await inv("deck_sync", { remove: false });
    }
  });
  expect(r.state?.state === "synced", JSON.stringify(r));
  expect(second?.err, "a second send was accepted");
  expect(sync?.err, "a Deck sync ran during the copy");
  const p = verify([big]);
  expect(!p.length, p.join("; "));
  return `second send: ${second.err} · sync: ${sync.err}`;
});

/** Closes Fit gracefully (never a force kill). Returns a function that starts it again for this run. */
function closeFit() {
  const fitExe = execSync(`pwsh -NoProfile -Command "(Get-Process 'Fit Steam Importer').Path"`, { encoding: "utf8" }).trim();
  const closeScript = join(import.meta.dirname, "close-fit.ps1");
  execSync(`pwsh -NoProfile -Command ". '${closeScript}'; Close-Fit -Process (Get-Process 'Fit Steam Importer')"`, { stdio: "ignore" });
  return async () => {
    execSync(`pwsh -NoProfile -Command "Remove-Item Env:SSH_AUTH_SOCK -ErrorAction SilentlyContinue; $env:FIT_NO_AUTO_SYNC='1'; $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9333 --remote-debugging-address=127.0.0.1'; Start-Process '${fitExe}'"`, { stdio: "ignore" });
    await sleep(8000);
    await connect();
  };
}
/** Shortcuts on the Deck that start this game's copy. */
const tilesOnCopy = () => Number(ssh(`strings ~/.local/share/Steam/userdata/*/config/shortcuts.vdf | grep -cF ${q("/Games/Fit/" + NAME + "/")} || true`).trim());

await scenario("Fit closes mid copy, starts again and resumes", async () => {
  ssh(D + "rm -f " + q(big));
  await send(async (c) => {
    if (c.done > 60 * MB) return "stop";
  });
  const start = closeFit();
  await sleep(3000);
  const part = Number(ssh(D + "stat -c %s " + q(big + ".fit-part") + " 2>/dev/null || echo 0").trim());
  await start();
  const again = await send();
  expect(again.state?.state === "synced", JSON.stringify(again));
  expect(part > 30 * MB, "no part kept after Fit closed (" + part + ")");
  expect(again.toSend <= statSync(join(PC, big)).size - part + 64 * MB + MB, `the part was not reused after the restart (resent ${again.toSend})`);
  const p = verify([big]);
  expect(!p.length, p.join("; "));
  return `part ${Math.round(part / MB)} MB kept, resent ${Math.round(again.toSend / MB)} MB`;
});

await scenario("Same-size silent corruption on the Deck (content changed, size and time kept)", async () => {
  ssh(D + `cp -p ${q(medium)} /tmp/fit-ref && dd if=/dev/urandom of=${q(medium)} bs=4096 seek=1 count=1 conv=notrunc status=none && touch -r /tmp/fit-ref ${q(medium)} && rm /tmp/fit-ref`);
  const quick = (await check()).state;
  const damaged = await inv("deck_copy_verify", { key: KEY });
  expect(damaged.ok === 1, "Verify found " + JSON.stringify(damaged));
  for (let i = 0; i < 120 && (await copy())?.state !== "synced"; i++) await sleep(1000);
  const p = verify([medium]);
  expect(!p.length, p.join("; "));
  return `quick check said ${quick} (expected: it cannot see this); Verify found 1 damaged file and repaired it`;
});

await scenario("Fit closes mid update: the tile never starts a half-updated game", async () => {
  expect(tilesOnCopy() === 1, "before the update the copy has " + tilesOnCopy() + " tile(s)");
  // The game changes on the PC: a whole file to send again.
  const fd = execSync(`pwsh -NoProfile -Command "$f=[IO.File]::Open('${join(PC, big)}','Open','ReadWrite'); $f.Position=4096; $b=[byte[]]::new(16); (New-Object Random).NextBytes($b); $f.Write($b,0,16); $f.Close()"`);
  void fd;
  let awake = "";
  await send(async (c) => {
    if (c.done > 60 * MB) {
      awake = ssh("systemctl --user is-active fit-copying || true").trim();
      return "stop";
    }
  });
  const during = tilesOnCopy();
  const start = closeFit();
  await sleep(3000);
  const closed = tilesOnCopy();
  await start();
  const checked = await check();
  const afterCheck = tilesOnCopy();
  expect(awake === "active", "the Deck was not kept awake during the copy: " + awake);
  expect(during === 0 && closed === 0 && afterCheck === 0, `tiles on the copy: during ${during}, after close ${closed}, after restart ${afterCheck}`);
  const again = await send();
  expect(again.state?.state === "synced", JSON.stringify(again));
  expect(tilesOnCopy() === 1, "after the update the tile is not back");
  const p = verify([big]);
  expect(!p.length, p.join("; "));
  return `sleep lock ${awake}; no tile while half updated (state after restart: ${checked?.state}); tile back after the update`;
});

await scenario("A folder left by an interrupted removal is deleted on the next check", async () => {
  ssh('mkdir -p "$HOME/Games/Fit/Fit Chaos Leftover/data" && head -c 3000000 /dev/urandom > "$HOME/Games/Fit/Fit Chaos Leftover/data/x.pak"');
  await check();
  const left = ssh('[ -e "$HOME/Games/Fit/Fit Chaos Leftover" ] && echo there || echo gone').trim();
  const kept = ssh(D + "echo ok").trim();
  expect(left === "gone", "the leftover folder is still there");
  expect(kept === "ok", "the kept copy was removed too");
});

await scenario("The sleep lock ends by itself after the copy", async () => {
  for (let i = 0; i < 20 && ssh("systemctl --user is-active fit-copying || true").trim() === "active"; i++) await sleep(10000);
  const state = ssh("systemctl --user is-active fit-copying || true").trim();
  expect(state !== "active", "the Deck is still kept awake 3 minutes after the copy");
  return state;
});

console.log("\n# Summary");
for (const r of results) console.log(`${r.ok ? "PASS" : "FAIL"} ${r.name} (${r.s}s)${r.notes ? " · " + r.notes : ""}`);
process.exit(0);
