// Screenshots and checks: keyboard and a11y. Runs in order on one page per window size (see shots.mjs).
import { base, games, now, out, problems, replies, run } from "../harness.mjs";

export default async function ({ page, snap, width, height }) {
  await page.evaluate(() => { window.__restoreDeckInvoke(); document.getElementById("deck-setup-dialog").close(); });

  if (width === 1280) {
    // Chaos: one screenshot per failure state, all from mocked replies.
    const ok = (id, label, detail) => ({ id, label, state: "pass", detail });
    const bad = (id, label, detail, fix, state = "fail") => ({ id, label, state, detail, fix, doc: "https://github.com/eduvhc/fit-steam-importer/blob/main/docs/troubleshooting.md#x" });
    const healthy = [
      ok("settings", "Settings file", "Saved and readable."), ok("steam", "Steam on this PC", "12 shortcut(s), readable and writable."),
      ok("collections", "Collections", "Saved and readable."), ok("vibepollo", "Vibepollo", "Signed in · 14 app(s)"), ok("network", "Network and artwork sources", "The Steam store answers."),
      ok("deck-found", "Deck on the network", "steamdeck.local answers to its name."), ok("deck-ssh", "SSH port on the Deck", "Port 22 is open."),
      ok("deck-sign-in", "Signing in to the Deck", "Signed in as deck."), ok("deck-space", "Space on the Deck", "41.2 GB free."), ok("deck-steam", "Steam on the Deck", "Steam is installed and signed in."),
    ];
    const skip = (ids) => Object.fromEntries(ids.map((id) => [id, { state: "skip", detail: "Needs a working sign-in first." }]));
    const states = {
      "all-good": {},
      "ssh-not-configured": { "deck-found": bad("deck-found", "Deck on the network", "No Deck address yet. Open Set up connection and use Find my Deck.", "deck-setup"), ...skip(["deck-ssh", "deck-sign-in", "deck-space", "deck-steam"]) },
      "wrong-password": { "deck-sign-in": bad("deck-sign-in", "Signing in to the Deck", "Wrong Deck password. Open Settings → Steam Deck → Set up connection and enter the Deck password again.", "deck-setup"), ...skip(["deck-space", "deck-steam"]) },
      "host-key-changed": { "deck-sign-in": bad("deck-sign-in", "Signing in to the Deck", "The Deck's SSH host key changed. If you reset or reinstalled the Deck, choose Trust the new key.", "deck-setup"), ...skip(["deck-space", "deck-steam"]) },
      "deck-offline": { "deck-ssh": bad("deck-ssh", "SSH port on the Deck", "The Deck did not answer on port 22. Wake it and try again.", "retry"), "deck-sign-in": bad("deck-sign-in", "Signing in to the Deck", "Deck asleep or offline. Wake the Steam Deck and keep it on the same network as this PC.", "retry"), ...skip(["deck-space", "deck-steam"]) },
      "ssh-off": { "deck-ssh": bad("deck-ssh", "SSH port on the Deck", "SSH is off on the Deck. In Desktop Mode, open Konsole and run sudo systemctl enable --now sshd.", "retry"), ...skip(["deck-sign-in", "deck-space", "deck-steam"]) },
      "deck-disk-full": { "deck-space": bad("deck-space", "Space on the Deck", "Only 12 MB free. Free some space on the Deck; artwork needs room.", "retry") },
      "steam-missing": { steam: bad("steam", "Steam on this PC", "Steam was not found in the registry. Install Steam or sign in to it once, then check again.", "redetect-steam") },
      "steam-locked": { steam: bad("steam", "Steam on this PC", "Steam's shortcuts file is read-only, so Fit cannot add games. Clear Read-only in its Properties.", "redetect-steam", "warn") },
      "settings-damaged": { settings: bad("settings", "Settings file", "The settings file is damaged, so Fit is using its defaults. Repair saves a copy of the damaged file and writes a clean one.", "repair-settings") },
      "collections-damaged": { collections: bad("collections", "Collections", "The collections file is damaged. Fit keeps a copy and starts from an empty list the next time you change one.", "retry") },
      "vibepollo-down": { vibepollo: bad("vibepollo", "Vibepollo", "Vibepollo is not answering. Make sure it is running on this PC, then retry.", "retry") },
      "vibepollo-auth": { vibepollo: bad("vibepollo", "Vibepollo", "Vibepollo did not accept the saved password. Sign in again.", "vibepollo-sign-in") },
      "vibepollo-garbage": { vibepollo: bad("vibepollo", "Vibepollo", "Vibepollo answered with something Fit does not understand. Update Vibepollo, then retry.", "retry") },
      "no-network": { network: bad("network", "Network and artwork sources", "No internet connection, so Fit cannot download covers. Your games still work; check the connection and retry.", "retry") },
      "rate-limited": { network: bad("network", "Network and artwork sources", "The Steam store asked Fit to slow down. Covers will load again in a few minutes.", "retry", "warn") },
    };
    states["everything-down"] = { ...states["steam-missing"], ...states["vibepollo-down"], ...states["no-network"], ...states["deck-offline"], ...states["settings-damaged"] };
    await page.evaluate((healthy) => {
      const original = window.__TAURI__.core.invoke;
      window.__chaos = {};
      window.__TAURI__.core.invoke = (command, args) => {
        if (command === "troubleshoot_items") return Promise.resolve(healthy.map(({ id, label }) => ({ id, label })).concat([{ id: "updates", label: "Updates" }]));
        if (command === "troubleshoot_check") {
          const base = healthy.find((item) => item.id === args.id);
          return new Promise((resolve) => setTimeout(() => resolve({ ...base, ...(window.__chaos[args.id] || {}) }), 5));
        }
        if (command === "update_check") return Promise.resolve(null);
        if (command === "report_preview") return Promise.resolve({ summary: "Fit Steam Importer 1.0.0\nWindows 11 Pro 25H2 (build 26300)\n\n" + (args.context || "") + "\n\nLast Deck run: sync · failed\n  Connect Failed: Deck asleep or offline\n  Host: deck@<ip>", files: [{ name: "report.txt", text: "Checks\n[ok] Steam C:\\Users\\<user>\\Steam" }, { name: "debug.log", text: "12:01 scan · 14 games\n12:02 Deck <ip> timed out" }] });
        return original(command, args);
      };
      window.__restoreChaos = () => (window.__TAURI__.core.invoke = original);
    }, healthy);
    for (const [name, failing] of Object.entries(states)) {
      await page.evaluate(async ([failing]) => {
        window.__chaos = failing;
        const module = await import("./support.js");
        document.getElementById("troubleshoot-dialog").close();
        await module.openTroubleshoot();
      }, [failing]);
      await page.waitForTimeout(150);
      const seen = await page.evaluate(() => ({
        open: document.getElementById("troubleshoot-dialog").open,
        summary: document.getElementById("troubleshoot-summary").textContent,
        rows: [...document.querySelectorAll("#troubleshoot-steps .setup-row")].map((row) => [row.dataset.state, row.querySelector(".support-tools .play, .support-tools .secondary-button")?.textContent || "", row.textContent]),
      }));
      const failed = seen.rows.filter(([state]) => state === "fail" || state === "warn");
      if (!seen.open) problems.push(`chaos ${name}: the troubleshooter did not open`);
      if (name === "all-good" ? seen.summary !== "Everything looks good." : !/need(s)? attention/.test(seen.summary)) problems.push(`chaos ${name}: summary ${JSON.stringify(seen.summary)}`);
      if (failed.some(([, fix]) => !fix)) problems.push(`chaos ${name}: a problem without a fix: ${JSON.stringify(failed)}`);
      if (seen.rows.some(([state, , text]) => state === "running" || /os error|panicked|undefined/.test(text))) problems.push(`chaos ${name}: raw or stuck rows ${JSON.stringify(seen.rows)}`);
      await snap(`chaos-${name}`, 50);
    }
    await page.evaluate(() => document.getElementById("troubleshoot-dialog").close());
    await page.evaluate(async () => {
      document.querySelectorAll(".toast").forEach((item) => item.remove());
      (await import("./activity.js")).toast("Could not reach Vibepollo at https://localhost:47990/api/apps: error sending request for url (https://localhost:47990/api/apps): connection refused (os error 10061)", "bad");
    });
    await page.waitForTimeout(100);
    const toastSeen = await page.evaluate(() => {
      const item = [...document.querySelectorAll("#toasts .toast")].pop();
      return { text: item?.querySelector(".toast-text")?.textContent, buttons: [...(item?.querySelectorAll("button.toast-undo") || [])].map((button) => button.textContent) };
    });
    if (toastSeen.text !== "Could not reach Vibepollo.") problems.push("chaos error toast shows raw text: " + JSON.stringify(toastSeen));
    if (toastSeen.buttons.join("|") !== "Troubleshoot|Report problem") problems.push("chaos error toast actions: " + JSON.stringify(toastSeen));
    await snap("chaos-error-toast", 50);
    await page.evaluate(() => [...document.querySelectorAll("#toasts .toast button.toast-undo")].pop()?.click());
    await page.waitForTimeout(300);
    const report = await page.evaluate(() => ({ open: document.getElementById("report-dialog").open, title: document.getElementById("report-title").value, summary: document.getElementById("report-summary").textContent, files: document.querySelectorAll("#report-files details").length }));
    if (!report.open || !report.title || !report.summary.includes("<ip>") || report.files !== 2 || /os error/.test(report.summary)) problems.push("report preview: " + JSON.stringify(report));
    await snap("report-preview", 50);
    await page.evaluate(() => { document.getElementById("report-dialog").close(); window.__restoreChaos(); document.querySelectorAll(".toast").forEach((item) => item.remove()); });
  }
  if (width === 1280) {
    // Live presence and notification repeats, all through delta events.
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
    let seq = 2000;
    const delta = (body) => page.evaluate(([body, seq]) => window.__fitEvents["fit://delta"]({ payload: { seq, ...body } }), [body, ++seq]);
    const state = () => page.evaluate(() => ({ chip: document.getElementById("deck-chip").getAttribute("aria-label"), toasts: [...document.querySelectorAll("#toasts .toast .toast-text")].map((node) => node.textContent) }));
    await delta({ status: { deckOnline: true, vibepolloUp: true, networkOnline: true } });
    await page.waitForTimeout(100);
    await delta({ status: { deckOnline: false } });
    await delta({ status: { deckOnline: false } });
    await page.waitForTimeout(150);
    let seen = await state();
    if (seen.chip !== "Steam Deck offline" || seen.toasts.filter((text) => text === "Steam Deck went offline").length !== 1) problems.push("live: Deck offline " + JSON.stringify(seen));
    await snap("live-deck-offline", 50);
    await delta({ status: { deckOnline: true } });
    await page.waitForTimeout(150);
    seen = await state();
    if (seen.chip !== "Steam Deck online" || seen.toasts.filter((text) => text === "Steam Deck connected").length !== 1) problems.push("live: Deck online " + JSON.stringify(seen));
    await delta({ status: { networkOnline: false, vibepolloUp: false } });
    await page.waitForTimeout(150);
    seen = await state();
    if (!seen.toasts.some((text) => text.startsWith("No internet")) || !seen.toasts.includes("Vibepollo stopped answering")) problems.push("live: network and Vibepollo " + JSON.stringify(seen));
    await snap("live-services-down", 50);
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
    for (let i = 0; i < 3; i++) { await page.keyboard.press("F5"); await page.waitForTimeout(60); }
    const entry = { time: Math.floor(Date.now() / 1000), kind: "deck-failed", game: null, message: "Deck sync failed", detail: "" };
    await delta({ append: [entry] });
    await delta({ append: [entry] });
    await page.evaluate(async () => { const { toast } = await import("./activity.js"); toast("Could not reach the Deck.", "bad"); toast("Could not reach the Deck.", "bad"); });
    await page.waitForTimeout(250);
    seen = await state();
    const count = (text) => seen.toasts.filter((item) => item === text).length;
    if (count("Could not reach the Deck.") !== 1 || seen.toasts.length > 2) problems.push("live: repeated notifications " + JSON.stringify(seen));
    await snap("live-no-repeats", 50);
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
    await delta({ status: { networkOnline: true, vibepolloUp: true } });
    await page.waitForTimeout(100);
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
  }  if (width === 1280) {
    await page.keyboard.press("Control+k");
    await page.keyboard.type("hades");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(200);
    const opened = await page.evaluate(() => [document.getElementById("featured")?.textContent, document.getElementById("palette-dialog").open]);
    if (opened[0] !== "Hades" || opened[1]) problems.push("Ctrl+K, typing and Enter did not open Hades: " + JSON.stringify(opened));
    await page.keyboard.press("Control+k");
    await page.keyboard.type("troubleshoot");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("Enter");
    await page.waitForTimeout(300);
    if (!(await page.evaluate(() => document.getElementById("troubleshoot-dialog").open))) problems.push("the palette did not run Troubleshoot from the keyboard");
    await page.evaluate(() => document.getElementById("troubleshoot-dialog")?.close());
  }
  if (width === 1280) {
    const undo = await page.evaluate(async () => {
      const menu = await import("./game-menu.js");
      const { store } = await import("./live.js");
      const game = store.get().games.find((item) => item.name === "Hades");
      window.__calls = [];
      document.querySelectorAll(".toast").forEach((item) => item.remove());
      const removal = menu.runBulk(false, "vibepollo", [game]);
      await new Promise((resolve) => setTimeout(resolve, 50));
      const confirmOpen = document.getElementById("confirm-dialog").open;
      window.__fitEvents["fit://delta"]({ payload: { seq: 5900, status: { busy: true } } });
      window.__fitEvents["fit://delta"]({ payload: { seq: 5901, status: { busy: false, undo: 4242 } } });
      await removal;
      await new Promise((resolve) => setTimeout(resolve, 600));
      const button = document.querySelector("#toasts .toast-undo");
      const text = button?.closest(".toast").textContent;
      button?.click();
      await new Promise((resolve) => setTimeout(resolve, 50));
      return { confirmOpen, text, calls: window.__calls.map(([command, args]) => command + (args?.id ? ":" + args.id : "")) };
    });
    if (undo.confirmOpen) problems.push("removal still asks for confirmation");
    if (!undo.text?.includes("Stopped streaming")) problems.push("no Undo notification after a removal: " + undo.text);
    if (!undo.calls.includes("library_undo_removal:4242")) problems.push("Undo did not call undo_removal: " + undo.calls.join(", "));
    await page.evaluate(async () => {
      const menu = await import("./game-menu.js");
      const { store } = await import("./live.js");
      await menu.setDeck([store.get().games[0]], false);
    });
    await snap("undo-toast", 300);
    await page.evaluate(() => document.querySelectorAll(".toast").forEach((item) => item.remove()));
  }
}
