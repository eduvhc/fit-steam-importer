import { tauri, calls } from "./setup.js";
import test from "node:test";
import assert from "node:assert/strict";

const { renderClients } = await import("../ui/clients.js");
const { withVibepollo, signInRequired } = await import("../ui/account.js");

test("opening the Clients page only lists clients", async () => {
  tauri.reset();
  tauri.handle("clients_list", [
    { uuid: "TV", name: "TV Sony Bravia", connected: false, lastSeen: 1796674787000, perm: 117448448, displayMode: "", allowClientCommands: false },
    { uuid: "DECK", name: "Steam Deck OLED", connected: false, lastSeen: 1796656646000, perm: 119480064, displayMode: "", allowClientCommands: true },
  ]);
  await renderClients();
  assert.deepEqual(calls.map((call) => call.command), ["clients_list"]);
});

test("a failed listing is shown instead of throwing", async () => {
  tauri.reset();
  tauri.handle("clients_list", () => Promise.reject(signInRequired));
  await renderClients();
  assert.deepEqual(calls.map((call) => call.command), ["clients_list"]);
});

test("withVibepollo passes results through and rethrows other errors", async () => {
  assert.equal(await withVibepollo(async () => 42), 42);
  await assert.rejects(withVibepollo(async () => Promise.reject("Vibepollo returned 500")), /500/);
});
