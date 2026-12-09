/** A stable hue per title, so covers without art are told apart at a glance. @param {string} name */
export function hueOf(name) {
  let hash = 0;
  for (const char of String(name)) hash = (hash * 31 + (char.codePointAt(0) ?? 0)) >>> 0;
  return 185 + (hash % 70);
}

/** The first letter or digit of a title, for the monogram on covers without art. @param {string} name */
export function initialOf(name) {
  const match = String(name).match(/[\p{L}\p{N}]/u);
  return match ? match[0].toUpperCase() : "";
}
