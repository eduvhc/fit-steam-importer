import test from "node:test";
import assert from "node:assert/strict";
import { dueForCheck, progressText } from "../ui/updates-model.js";

test("the quiet update check runs at most once a day", () => {
  const now = Date.UTC(2026, 0, 2, 12);
  assert.equal(dueForCheck(null, now), true);
  assert.equal(dueForCheck("garbage", now), true);
  assert.equal(dueForCheck(String(now - 60 * 60 * 1000), now), false);
  assert.equal(dueForCheck(String(now - 25 * 60 * 60 * 1000), now), true);
  assert.equal(dueForCheck(String(now + 60 * 60 * 1000), now), true, "a clock moved backwards does not block checks");
});

test("download progress reads as a quiet percentage", () => {
  assert.equal(progressText(0, null), "Downloading update…");
  assert.equal(progressText(42, 100), "Downloading update · 42%");
  assert.equal(progressText(150, 100), "Downloading update · 100%");
});
