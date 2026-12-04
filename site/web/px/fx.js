// Ported from the owner's design (fx.ts) @ 8bba8d92: TypeScript with its types erased, otherwise as written.
// Modified: driver() also takes the page itself (document.scrollingElement) as its scroller: the site scrolls natively
// (docs/site.md), where the design scrolled an inner element.
/**
 * Ghosting and depth for DOM elements.
 * - afterimage: old content lingers as dim phosphor.
 * - tear: horizontal bands rip sideways for three frames.
 * - fly: move an element with echoes that catch up late.
 * - driver: turns scroll and pointer into CSS variables and per-element depth offsets.
 */
import { rng } from "./flicker.js";

export const EASE_OUT = "cubic-bezier(.22,1,.36,1)";
export const EASE_MOVE = "cubic-bezier(.65,0,.35,1)";
export const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** A lifeless copy of `el`, laid exactly over it. */
function ghost(el) {
  const host = el.offsetParent                      ;
  if (!host) return null;
  const g = el.cloneNode(true)               ;
  const cs = getComputedStyle(el);
  g.removeAttribute("id");
  g.removeAttribute("data-tube");
  g.querySelectorAll("[id],[data-tube]").forEach((n) => { n.removeAttribute("id"); n.removeAttribute("data-tube"); });
  g.setAttribute("aria-hidden", "true");
  g.inert = true;
  g.classList.add("px-ghost");
  Object.assign(g.style, {
    position: "absolute", left: `${el.offsetLeft}px`, top: `${el.offsetTop}px`, width: `${el.offsetWidth}px`, height: `${el.offsetHeight}px`,
    margin: "0", boxSizing: "border-box", pointerEvents: "none", transition: "none",
    // Inherited styles would otherwise come from the new parent.
    font: cs.font, color: cs.color, letterSpacing: cs.letterSpacing, textTransform: cs.textTransform, textAlign: cs.textAlign, lineHeight: cs.lineHeight,
  });
  host.append(g);
  return g;
}
const done = (a, g) => a.finished.catch(() => {}).finally(() => g.remove());

/** Call just before replacing `el`'s content: the old content stays for a moment and fades like phosphor. */
export function afterimage(el, ms = 520) {
  if (!el || reduced()) return;
  const g = ghost(el);
  if (g) done(g.animate([{ opacity: 0.5, filter: "blur(0)" }, { opacity: 0.28, offset: 0.25 }, { opacity: 0, filter: "blur(2px)" }], { duration: ms, easing: "ease-out" }), g);
}

/** An impact: bands of `el` tear sideways in hard cuts. The first band takes the tube colour. */
export function tear(el, seed = 1, bands = 2) {
  if (!el || reduced()) return;
  const r = rng(seed);
  for (let i = 0; i < bands; i++) {
    const g = ghost(el);
    if (!g) return;
    const top = r() * 78, h = 8 + r() * 16, dx = (r() < 0.5 ? -1 : 1) * (10 + r() * 30);
    g.style.clipPath = `inset(${top}% 0 ${Math.max(0, 100 - top - h)}% 0)`;
    if (!i) g.style.color = "var(--tube)";
    const step = "steps(1, end)";
    done(g.animate([
      { transform: `translateX(${dx}px)`, easing: step },
      { transform: `translateX(${-dx * 0.5}px)`, offset: 0.4, easing: step },
      { transform: `translateX(${dx * 0.25}px)`, offset: 0.72, easing: step },
      { transform: "translateX(0)" },
    ], { duration: 170 }), g);
  }
}

/** Animate `el` with the same keyframes on `echoes` copies behind it, each later and a value darker. */
export function fly(el, frames, opts, echoes = 2) {
  const a = el.animate(frames, opts);
  if (reduced()) return a;
  for (let i = 1; i <= echoes; i++) {
    const g = ghost(el);
    if (!g) break;
    el.before(g);
    g.style.filter = `brightness(${Math.max(0.08, 0.54 / i)})`;
    done(g.animate(frames, { ...opts, delay: i * 55, fill: "both" }), g);
  }
  return a;
}

/**
 * One loop for the whole page. It writes --sy (scroll px), --vy (scroll velocity,
 * clamped, for echo offsets) and --mx/--my (pointer, -1..1) on `root`, and gives
 * every [data-z] element a --py offset so far things lag behind the scroll.
 */
export function driver(root, scroller, onSpeed) {
  const still = reduced();
  const pointer = { x: 0, y: 0 }, soft = { x: 0, y: 0 };
  let items = [];
  let y = scroller.scrollTop, v = 0, lastY = -1, lastT = performance.now(), raf = 0, shown = "";

  const measure = () => {
    // Modified: the page's own scroller sits at the viewport's top whatever the scroll.
    const top = scroller === document.scrollingElement ? 0 : scroller.getBoundingClientRect().top;
    items = [...root.querySelectorAll("[data-z]")].map((el) => {
      el.style.setProperty("--py", "0");
      const b = el.getBoundingClientRect();
      return { el, z: +el.dataset.z, mid: b.top - top + scroller.scrollTop + b.height / 2 };
    });
    lastY = -1;
    wake(); // Modified
  };
  const ro = new ResizeObserver(measure);
  ro.observe(scroller);
  if (scroller.firstElementChild) ro.observe(scroller.firstElementChild);

  const move = (e) => {
    // Modified: on the page itself the pointer is measured against the viewport, not the whole document.
    const b = root === document.documentElement ? { left: 0, top: 0, width: innerWidth, height: innerHeight } : root.getBoundingClientRect();
    pointer.x = ((e.clientX - b.left) / b.width) * 2 - 1;
    pointer.y = ((e.clientY - b.top) / b.height) * 2 - 1;
    wake(); // Modified
  };
  root.addEventListener("pointermove", move, { passive: true });
  // Modified: the loop runs only while the page scrolls or the pointer moves, and stops once both have settled.
  const scrolls = scroller === document.scrollingElement ? window : scroller; // Modified: the page scrolls on window
  scrolls.addEventListener("scroll", wake, { passive: true }); // Modified

  const tick = (now) => {
    raf = 0; // Modified
    if (document.hidden) return;
    const dt = Math.max(1, now - lastT);
    lastT = now;
    const sy = scroller.scrollTop, vh = scroller.clientHeight;
    const inst = (sy - y) / dt;
    y = sy;
    v += (inst - v) * 0.25;
    if (Math.abs(v) < 0.002) v = 0;
    if (inst) onSpeed?.(Math.abs(v));
    soft.x += (pointer.x - soft.x) * 0.08; soft.y += (pointer.y - soft.y) * 0.08;
    // Modified: keep going until the scroll velocity is spent and the soft pointer has caught up.
    if (inst || v || Math.abs(pointer.x - soft.x) + Math.abs(pointer.y - soft.y) > 0.002) raf = requestAnimationFrame(tick);
    if (still) return;
    const vars = `${sy.toFixed(1)}|${v.toFixed(3)}|${soft.x.toFixed(3)}|${soft.y.toFixed(3)}`;
    if (vars === shown) return;
    shown = vars;
    const s = root.style;
    s.setProperty("--sy", sy.toFixed(1));
    s.setProperty("--vy", `${Math.max(-26, Math.min(26, v * 14)).toFixed(2)}px`);
    s.setProperty("--mx", soft.x.toFixed(3));
    s.setProperty("--my", soft.y.toFixed(3));
    if (sy !== lastY) {
      lastY = sy;
      for (const it of items) {
        const off = it.mid - sy - vh / 2;
        if (Math.abs(off) < vh) it.el.style.setProperty("--py", (off * it.z * -0.12).toFixed(1));
      }
    }
  };
  function wake() { // Modified
    if (raf) return;
    lastT = performance.now();
    raf = requestAnimationFrame(tick);
  }
  wake(); // Modified

  return {
    pointer,
    scroll: () => scroller.scrollTop / Math.max(1, scroller.clientHeight),
    speed: () => Math.abs(v),
    measure,
    stop() {
      cancelAnimationFrame(raf);
      ro.disconnect();
      root.removeEventListener("pointermove", move);
      scrolls.removeEventListener("scroll", wake); // Modified
    },
  };
}
