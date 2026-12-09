const DAY = 24 * 60 * 60 * 1000;

export const dueForCheck = (last, now = Date.now()) => !(Number(last) > 0 && now - Number(last) < DAY && now >= Number(last));
