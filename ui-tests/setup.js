function node() {
  const fields = new Map();
  const proxy = new Proxy(function () {}, {
    get(_, prop) {
      if (prop === Symbol.iterator) return function* () {};
      if (prop === Symbol.toPrimitive) return () => "";
      if (prop === "then") return undefined;
      if (prop === "length") return 0;
      if (!fields.has(prop)) fields.set(prop, node());
      return fields.get(prop);
    },
    set(_, prop, value) {
      fields.set(prop, value);
      return true;
    },
    apply: () => node(),
    construct: () => node(),
  });
  return proxy;
}

const handlers = new Map();
const listeners = new Map();
export const calls = [];

export const tauri = {
  handle(command, reply) {
    handlers.set(command, reply);
  },
  reset() {
    handlers.clear();
    calls.length = 0;
  },
  calls: (command) => calls.filter((call) => call.command === command).map((call) => call.args),
  emit(name, payload) {
    for (const listener of listeners.get(name) || []) listener({ event: name, payload });
  },
};

const storage = new Map();
Object.assign(globalThis, {
  window: globalThis,
  document: node(),
  localStorage: {
    getItem: (key) => (storage.has(key) ? storage.get(key) : null),
    setItem: (key, value) => storage.set(key, String(value)),
    removeItem: (key) => storage.delete(key),
  },
  matchMedia: () => ({ matches: false, addEventListener() {} }),
  addEventListener() {},
  removeEventListener() {},
  requestAnimationFrame: (callback) => setTimeout(callback, 0),
  getComputedStyle: () => node(),
  __TAURI__: {
    core: {
      invoke: async (command, args) => {
        calls.push({ command, args });
        const reply = handlers.get(command);
        return typeof reply === "function" ? reply(args) : reply;
      },
      Channel: class { onmessage() {} },
    },
    event: {
      listen: async (name, listener) => {
        if (!listeners.has(name)) listeners.set(name, new Set());
        listeners.get(name).add(listener);
        return () => listeners.get(name).delete(listener);
      },
    },
    app: { getVersion: async () => "1.0.0" },
    window: { getCurrentWindow: () => node() },
  },
});
