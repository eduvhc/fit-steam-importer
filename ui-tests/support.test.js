import { test } from "node:test";
import assert from "node:assert/strict";
import { cleanError, summaryOf, reportContext, defaultTitle, FIX_LABELS } from "../ui/support-model.js";

test("errors keep the plain sentence and drop the technical tail", () => {
  assert.equal(cleanError("Could not reach Vibepollo at https://localhost:47990/api/apps: error sending request (os error 10061)"), "Could not reach Vibepollo.");
  assert.equal(cleanError("Error: Wrong Deck password. Open Settings → Steam Deck → Set up connection and enter it again. Then retry. More."), "Wrong Deck password. Open Settings → Steam Deck → Set up connection and enter it again.");
  assert.equal(cleanError("Could not save C:\\x\\settings.json: Access is denied. (os error 5)"), "Could not save C:\\x\\settings.json: Access is denied.");
  assert.equal(cleanError(""), "Something went wrong.");
  assert.ok(cleanError("x ".repeat(200)).length <= 181);
});

test("the summary says everything is fine or where to start", () => {
  assert.equal(summaryOf([{ state: "pass", label: "Steam" }]), "Everything looks good.");
  assert.equal(summaryOf([{ state: "warn", label: "Network" }, { state: "fail", label: "Steam" }]), "2 things need attention. Start with Steam.");
  assert.equal(summaryOf([], true), "Checking…");
});

test("report context lists the error and each check", () => {
  const text = reportContext({ error: "Deck asleep.", checks: [{ state: "fail", label: "Deck", detail: "No answer." }] });
  assert.equal(text, "What failed: Deck asleep.\nTroubleshooter:\n  [fail] Deck: No answer.");
  assert.equal(defaultTitle("Deck asleep or offline. Wake it."), "Deck asleep or offline");
});

test("every fix the backend can suggest has a button label", () => {
  for (const fix of ["retry", "redetect-steam", "deck-setup", "vibepollo-sign-in", "clear-store-cache", "repair-settings", "restore-settings"]) assert.ok(FIX_LABELS[fix], fix);
});

test("command errors carry a kind and still read as their message", async () => {
  const { FitError } = await import("../ui/common.js");
  const busy = new FitError({ kind: "busy", message: "Wait for the current operation to finish." });
  assert.equal(String(busy), "Wait for the current operation to finish.");
  assert.equal(cleanError(busy), "Wait for the current operation to finish.");
  assert.equal(cleanError(new FitError({ kind: "io", message: "Access is denied. (os error 5)" })), "Access is denied.");
});
