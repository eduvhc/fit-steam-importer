import test from "node:test";
import assert from "node:assert/strict";
import { checklist, setupComplete, SETUP_STEPS } from "../ui/setup-model.js";

const ready = {
  integrations: { steam: { account: "123456789" }, vibepolloUser: "admin", sgdbKey: true },
  settings: { deckEnabled: true, deckHost: "steamdeck.local", gamesFolder: "D:/Games" },
  deckOnline: true,
  folderKind: "dir",
  games: 16,
};

test("the checklist has one row per setup step in order", () => {
  assert.deepEqual(checklist(ready).map((row) => row.id), SETUP_STEPS);
  assert.ok(checklist(ready).every((row) => row.ok && !row.fix));
  assert.equal(setupComplete(checklist(ready)), true);
});

test("missing pieces get a Fix button and only required ones block completion", () => {
  const rows = checklist({ ...ready, integrations: { steam: null, steamError: "Steam is not installed" }, deckOnline: false, folderKind: "missing" });
  const by = Object.fromEntries(rows.map((row) => [row.id, row]));
  assert.equal(by.steam.status, "Steam is not installed");
  assert.equal(by.vibepollo.fix, "Sign in");
  assert.equal(by.sgdb.optional, true);
  assert.match(by.deck.status, /Not reachable/);
  assert.equal(by.folder.fix, "Choose");
  assert.equal(setupComplete(rows), false);
  const optionalOnly = checklist({ ...ready, integrations: { ...ready.integrations, sgdbKey: false }, settings: { ...ready.settings, deckEnabled: false } });
  assert.equal(setupComplete(optionalOnly), true);
});

test("the Deck row follows the live reachability", () => {
  const deck = (deckOnline) => checklist({ ...ready, deckOnline }).find((row) => row.id === "deck");
  assert.equal(deck(true).ok, true);
  assert.match(deck(null).status, /Checking/);
  assert.equal(deck(false).fix, "Test");
});
