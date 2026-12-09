import test from "node:test";
import assert from "node:assert/strict";
import { signInText, offers, hostKeyChanged, SETUP_STEPS } from "../ui/deck-setup-model.js";

test("the sheet says how Fit signs in", () => {
  assert.equal(signInText({ auth: "password" }), "Fit signs in with the Deck password.");
  assert.equal(signInText({ auth: "key" }), "Fit signs in with Fit's own key.");
  assert.equal(signInText({}), "Fit signs in with a key from your SSH agent.");
});

test("Use a key instead needs a saved password and goes away once the key is used", () => {
  assert.equal(offers({ auth: "password", hasPassword: true }, null).useKey, true);
  assert.equal(offers({ auth: "agent", hasPassword: false }, null).useKey, false);
  assert.equal(offers({ auth: "key", hasPassword: true }, null).useKey, false);
});

test("Trust the new key only appears after a host key change", () => {
  const changed = { ok: false, message: "The Deck's SSH host key changed. If you reset or reinstalled the Deck, …" };
  assert.equal(hostKeyChanged(changed.message), true);
  assert.equal(offers({ auth: "password", hasPassword: true }, changed).trustNewKey, true);
  assert.equal(offers({ auth: "password", hasPassword: true }, { ok: false, message: "Wrong Deck password. Enter it again." }).trustNewKey, false);
  assert.equal(offers({ auth: "password", hasPassword: true }, { ok: true, message: "Connected" }).trustNewKey, false);
});

test("the steps give the exact commands to type on the Deck", () => {
  assert.deepEqual(SETUP_STEPS.map((step) => step.code), ["passwd", "sudo systemctl enable --now sshd"]);
  assert.equal(SETUP_STEPS[1].link?.url, "https://github.com/eduvhc/decky-ssh-toggle", "the SSH step links SSH Toggle");
});
