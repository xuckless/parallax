/**
 * Gallery previews (`?preview=1`) loop an idea's quirk on their own. `every` runs `fn` on an interval,
 * skipping ticks while the tab is hidden. Returns a stop function.
 */
export function every(ms: number, fn: (n: number) => void, first = ms): () => void {
  let n = 0, id = 0;
  const tick = () => {
    if (!document.hidden) fn(n++);
    id = window.setTimeout(tick, ms);
  };
  id = window.setTimeout(tick, first);
  return () => clearTimeout(id);
}

/** Press somewhere inside `target` as if the user had clicked there (for click-driven ideas). */
export function pressAt(target: HTMLElement, fx: number, fy: number) {
  const r = target.getBoundingClientRect();
  const init = { clientX: r.left + r.width * fx, clientY: r.top + r.height * fy, bubbles: true, pointerId: 1, isPrimary: true, button: 0 };
  target.dispatchEvent(new PointerEvent("pointerdown", init));
  target.dispatchEvent(new PointerEvent("pointerup", init));
}
