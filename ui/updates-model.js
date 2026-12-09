const DAY = 24 * 60 * 60 * 1000;

/** @param {string | null} last @param {number} [now] */
export const dueForCheck = (last, now = Date.now()) => !(Number(last) > 0 && now - Number(last) < DAY && now >= Number(last));

/** @param {number} done @param {number | null} [total] */
export function progressText(done, total) {
  if (!total || !(total > 0)) return "Downloading update…";
  return `Downloading update · ${Math.min(100, Math.floor((done / total) * 100))}%`;
}
