const DAY = 24 * 60 * 60 * 1000;

export const dueForCheck = (last, now = Date.now()) => !(Number(last) > 0 && now - Number(last) < DAY && now >= Number(last));

export function progressText(done, total) {
  if (!(total > 0)) return "Downloading update…";
  return `Downloading update · ${Math.min(100, Math.floor((done / total) * 100))}%`;
}
