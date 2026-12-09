// Troubleshoot and Report a problem: the parts that need no DOM.

export const FIX_LABELS = {
  retry: "Retry",
  "redetect-steam": "Check again",
  "deck-setup": "Set up connection",
  "vibepollo-sign-in": "Sign in",
  "clear-store-cache": "Clear cache",
  "repair-settings": "Repair",
  "restore-settings": "Restore",
};

export const MARKS = { pass: "✓", warn: "!", fail: "✕", skip: "–", running: "…" };

// Errors reach the UI as text. Keep the plain sentence; the technical part stays in the log.
/** @param {unknown} raw @returns {string} */
export function cleanError(raw) {
  // A busy reply is already a plain request to wait; keep it word for word.
  if (raw instanceof Object && "kind" in raw && raw.kind === "busy" && "message" in raw) return String(raw.message);
  let text = String(raw ?? "").replace(/^Error:\s*/, "").trim();
  const colon = text.indexOf(": ");
  if (colon >= 12 && !/[.!?]/.test(text.slice(0, colon))) text = text.slice(0, colon);
  text = text.replace(/\s*\([^()]*(?:error|[:\\/]|\d{3,})[^()]*\)/gi, "");
  text = text.replace(/https?:\/\/\S+/g, "").replace(/\s{2,}/g, " ").trim();
  text = text.replace(/\s+(at|from|to|for|on)$/i, "").replace(/[\s:,;]+$/, "");
  if (text && !/[.!?…]$/.test(text)) text += ".";
  const sentences = text.match(/[^.!?…]+[.!?…]?/g) || [text];
  let out = sentences.slice(0, 2).join("").trim();
  if (out.length > 180) out = out.slice(0, 180).replace(/\s+\S*$/, "") + "…";
  return out || "Something went wrong.";
}
/** @typedef {{ id?: string, label: string, state: string, detail?: string }} Check */
/** @param {Check[]} checks @param {boolean} [running] */
export function summaryOf(checks, running = false) {
  if (running) return "Checking…";
  const bad = checks.filter((check) => check.state === "fail");
  const warn = checks.filter((check) => check.state === "warn");
  if (!bad.length && !warn.length) return "Everything looks good.";
  const first = bad[0] || warn[0];
  const count = bad.length + warn.length;
  return `${count} ${count === 1 ? "thing needs" : "things need"} attention. Start with ${first.label}.`;
}

/** @param {{ error?: string, checks?: Check[] }} [context] */
export function reportContext({ error = "", checks = [] } = {}) {
  const lines = [];
  if (error) lines.push("What failed: " + error);
  if (checks.length) {
    lines.push("Troubleshooter:");
    for (const check of checks) lines.push(`  [${check.state}] ${check.label}: ${check.detail}`);
  }
  return lines.join("\n");
}

/** @param {string} error */
export function defaultTitle(error) {
  const clean = error ? cleanError(error) : "";
  return clean ? clean.split(/[.!?]/)[0].slice(0, 80) : "";
}
