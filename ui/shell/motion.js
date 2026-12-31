// Animate the viewport once per intentional navigation, never thousands of covers.
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const running = new Map();
reduced.addEventListener("change", () => {
  for (const effect of running.values()) effect.cancel();
  running.clear();
});

/** @param {Element | null} node @param {number} direction */
export function reveal(node, direction = 0) {
  if (!node?.animate || reduced.matches) return;
  running.get(node)?.cancel();
  const offset = direction ? `translateX(${direction * 9}px)` : "translateY(5px)";
  const effect = node.animate([
    { opacity: 0.72, transform: offset },
    { opacity: 1, transform: "none" },
  ], { duration: 180, easing: "cubic-bezier(.2,.8,.2,1)" });
  running.set(node, effect);
  effect.onfinish = effect.oncancel = () => {
    if (running.get(node) === effect) running.delete(node);
  };
}
