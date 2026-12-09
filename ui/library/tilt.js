// Steam-style cover hover: one shared, rAF-throttled pointermove handler tilts the cover under the
// pointer (at most 6 degrees) and moves a light sheen with it. Only CSS variables change, and the CSS
// turns them into a transform, so thousands of covers cost nothing until one is hovered.
const MAX_TILT = 6;
const still = matchMedia("(prefers-reduced-motion: reduce)");

/** Where the pointer sits over a box, as -0.5..0.5 on each axis. @param {DOMRect} box @param {number} x @param {number} y */
export function tiltAt(box, x, y) {
  const clamp = (/** @type {number} */ value) => Math.max(-0.5, Math.min(0.5, value));
  const px = clamp((x - box.left) / box.width - 0.5);
  const py = clamp((y - box.top) / box.height - 0.5);
  return { rotateX: -py * 2 * MAX_TILT, rotateY: px * 2 * MAX_TILT, sheenX: (px + 0.5) * 100, sheenY: (py + 0.5) * 100 };
}

/** @param {HTMLElement} root */
export function wireTilt(root) {
  /** @type {HTMLElement | null} */
  let current = null;
  /** @type {PointerEvent | null} */
  let last = null;
  let frame = 0;
  const reset = () => {
    if (!current) return;
    current.style.removeProperty("--tilt-x");
    current.style.removeProperty("--tilt-y");
    current = null;
  };
  const paint = () => {
    frame = 0;
    if (!last || still.matches) return reset();
    const target = /** @type {Element | null} */ (last.target);
    const art = /** @type {HTMLElement | null} */ (target?.closest?.(".tile")?.querySelector(".art") ?? null);
    if (art !== current) reset();
    if (!art) return;
    current = art;
    const tilt = tiltAt(art.getBoundingClientRect(), last.clientX, last.clientY);
    art.style.setProperty("--tilt-x", tilt.rotateX.toFixed(2) + "deg");
    art.style.setProperty("--tilt-y", tilt.rotateY.toFixed(2) + "deg");
    art.style.setProperty("--sheen-x", tilt.sheenX.toFixed(1) + "%");
    art.style.setProperty("--sheen-y", tilt.sheenY.toFixed(1) + "%");
  };
  root.addEventListener("pointermove", (event) => {
    if (event.pointerType === "touch") return;
    last = event;
    frame ||= requestAnimationFrame(paint);
  }, { passive: true });
  root.addEventListener("pointerleave", () => {
    last = null;
    reset();
  });
}
