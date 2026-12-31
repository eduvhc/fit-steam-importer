import test from "node:test";
import assert from "node:assert/strict";
import { copyView, size } from "../ui/deck-copy-model.js";

const game = { name: "Hades", app_id: null, target: "D:\\Games\\Hades\\Hades.exe" };
const on = { deckEnabled: true };

test("only games from the games folder can be sent, and only with the Deck on", () => {
  assert.equal(copyView({ ...game, app_id: 10 }, on), null, "Steam games use Steam's own transfer");
  assert.equal(copyView({ ...game, target: "" }, on), null);
  assert.equal(copyView(game, { deckEnabled: false }), null);
  assert.deepEqual(copyView(game, on).actions.map((action) => action.id), ["send"]);
});

test("every state says what is happening and offers the next step", () => {
  const view = (deck_copy) => copyView({ ...game, deck_copy }, on);
  const copying = view({ state: "copying", done: 512 * 1024 ** 2, pending: 2 * 1024 ** 3, total: 2 * 1024 ** 3, free: 0, note: "40 MB/s · about 1 min left" });
  assert.equal(copying.progress, 0.25);
  assert.match(copying.title, /25%/);
  assert.match(copying.detail, /512 MB of 2\.0 GB · 40 MB\/s/);
  assert.deepEqual(copying.actions.map((action) => action.id), ["stop"]);
  assert.equal(view({ state: "copying", done: 0, pending: 0, note: "" }).title, "Getting ready to copy");
  const checking = view({ state: "copying", pending: 300, done: 300, note: "Checking every file" });
  assert.equal(checking.title, "Checking the copy");
  assert.equal(copyView({ ...game, target: "/games/Playable.x86_64" }, on), null);
  const synced = view({ state: "synced", total: 12 * 1024 ** 3, free: 40 * 1024 ** 3, pending: 0, done: 0, note: "" });
  assert.equal(synced.detail, "12.0 GB · 40.0 GB free on the Deck");
  assert.deepEqual(synced.actions.map((action) => action.id), ["verify", "remove"]);
  assert.deepEqual(view({ state: "outdated", pending: 3000, note: "Changed on the PC" }).actions.map((action) => action.id), ["send", "remove"]);
  assert.deepEqual(view({ state: "failed", note: "The Deck ran out of space." }).actions.map((action) => action.id), ["send", "remove"]);
  assert.equal(view({ state: "waiting", note: "The Deck is offline." }).detail, "The Deck is offline.");
  assert.deepEqual(view({ state: "waiting", note: "The Deck is offline." }).actions.map((action) => action.id), ["send", "remove"]);
  assert.equal(view({ state: "missing", note: "gone" }).actions[0].id, "remove");
});

test("sizes read naturally", () => {
  assert.equal(size(0), "0 B");
  assert.equal(size(1536), "2 KB");
  assert.equal(size(1.5 * 1024 ** 3), "1.5 GB");
  assert.equal(size(250 * 1024 ** 3), "250 GB");
});
