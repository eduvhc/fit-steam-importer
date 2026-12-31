/** @param {string} name */
function titleHash(name) {
  let hash = 0;
  for (const char of String(name)) hash = (hash * 31 + (char.codePointAt(0) ?? 0)) >>> 0;
  return hash;
}

const scenes = ["ember", "boreal", "orbit", "summit", "drift", "signal", "oasis", "night", "passage", "eclipse", "beacon", "sail"];

const backgrounds = new Map(scenes.map((scene) => [scene, `url("${new URL("../assets/scenes/" + scene + ".svg", import.meta.url).href}")`]));

/** @param {string} title */
export function sceneFor(title) {
  const hash = titleHash(title);
  return scenes[((hash ^ (hash >>> 16)) >>> 0) % scenes.length];
}

/** @param {HTMLElement} element @param {string} title */
export function setScene(element, title) {
  element.style.setProperty("--hue", ((titleHash(title) >>> 3) % 120 - 60) + "deg");
  element.style.setProperty("--scene", backgrounds.get(sceneFor(title)) ?? "");
}
