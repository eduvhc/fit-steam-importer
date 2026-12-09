// @ts-nocheck -- not yet typed for strict checkJs; remove this line to opt the file in (see jsconfig.json).
export const DELETE_LABEL = "Delete collection";
export const KIND_HINT = "Automatic: fills itself, can't be edited";

const unique = (keys) => [...new Set(keys)];
const change = (list, id, edit) => list.map((item) => (item.id === id ? edit({ ...item, games: [...item.games] }) : item));

export function addKeys(list, id, keys) {
  const target = list.find((item) => item.id === id);
  if (!target) return { list, added: [] };
  const added = unique(keys).filter((key) => !target.games.includes(key));
  return { list: added.length ? change(list, id, (item) => ({ ...item, games: [...item.games, ...added] })) : list, added };
}

export function removeKeys(list, id, keys) {
  const target = list.find((item) => item.id === id);
  if (!target) return { list, removed: [] };
  const removed = target.games.filter((key) => keys.includes(key));
  return { list: removed.length ? change(list, id, (item) => ({ ...item, games: item.games.filter((key) => !keys.includes(key)) })) : list, removed };
}

export function reorderKeys(list, id, keys, before) {
  const target = list.find((item) => item.id === id);
  if (!target || keys.includes(before)) return list;
  const moving = target.games.filter((key) => keys.includes(key));
  if (!moving.length) return list;
  const rest = target.games.filter((key) => !keys.includes(key));
  const at = before == null ? rest.length : rest.indexOf(before);
  rest.splice(at < 0 ? rest.length : at, 0, ...moving);
  if (rest.every((key, index) => key === target.games[index])) return list;
  return change(list, id, (item) => ({ ...item, games: rest }));
}

export function moveCollection(list, id, before) {
  const moved = list.find((item) => item.id === id);
  if (!moved || id === before) return list;
  const rest = list.filter((item) => item.id !== id);
  const at = rest.findIndex((item) => item.id === before);
  rest.splice(at < 0 ? rest.length : at, 0, moved);
  return rest;
}

export const cleanName = (name) => String(name || "").trim().replace(/[\u0000-\u001f]/g, "").slice(0, 60);

export function createCollection(list, name, keys = []) {
  const clean = cleanName(name);
  if (!clean) return { list, error: "Give the collection a name." };
  if (list.some((item) => item.name.toLowerCase() === clean.toLowerCase())) return { list, error: "There is already a collection called " + clean + "." };
  return { list: [...list, { id: "", name: clean, games: unique(keys), syncPc: false, syncDeck: false }], error: null };
}

export function renameCollection(list, id, name) {
  const clean = cleanName(name);
  if (!clean) return { list, error: "Give the collection a name." };
  if (list.some((item) => item.id !== id && item.name.toLowerCase() === clean.toLowerCase())) return { list, error: "There is already a collection called " + clean + "." };
  return { list: change(list, id, (item) => ({ ...item, name: clean })), error: null };
}

export const toggleSync = (list, id, field) => change(list, id, (item) => ({ ...item, [field]: !item[field] }));
export const deleteCollection = (list, id) => list.filter((item) => item.id !== id);

export function checklist(list, keys) {
  return list.map((item) => {
    const inside = keys.filter((key) => item.games.includes(key)).length;
    return { id: item.id, name: item.name, checked: inside === 0 ? "false" : inside === keys.length ? "true" : "mixed" };
  });
}

export function orderedIn(games, collection, keyOf) {
  const position = new Map(collection.games.map((key, index) => [key, index]));
  return [...games].sort((a, b) => (position.get(keyOf(a)) ?? Infinity) - (position.get(keyOf(b)) ?? Infinity));
}

export const plain = ({ members, ...collection }) => collection;

export function contrast(foreground, background) {
  const channel = (value) => {
    const c = value / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const luminance = (hex) => {
    const [r, g, b] = hex.replace("#", "").match(/../g).map((part) => channel(parseInt(part, 16)));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const [light, dark] = [luminance(foreground), luminance(background)].sort((a, b) => b - a);
  return (light + 0.05) / (dark + 0.05);
}
