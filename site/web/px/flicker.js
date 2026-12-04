// Ported from the owner's design (flicker.ts) @ 8bba8d92: TypeScript with its types erased, otherwise as written.
/**
 * The tube engine. Every lit element is a gas tube: it strikes through hard cuts
 * between off (0), dim (DIM) and on (1). Sequences are seeded, so a tube always
 * flickers the same way.
 */

export const DIM = 0.28;
const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export function rng(seed) {
  let s = typeof seed === "number" ? seed : [...seed].reduce((a, c) => (a * 31 + c.charCodeAt(0)) | 0, 7);
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Hard cuts: every keyframe holds its value until the next one. */
// Modified (photosensitivity, WCAG 2.3.1; docs/site.md): nothing whose area could pass the general flash threshold may
// flash more than three times in a second. The threshold is a quarter of a 10° field, 341 × 256 CSS px at 1024 × 768:
// 21,824 px². Rows: (largest area in px², most level swings in one sequence). A sequence over its row's swings becomes
// a ramp (off, dim, on), which never flashes. To change the rule: a row.
const SWINGS = [[21824 / 4, Infinity], [21824, 6], [Infinity, 2]];
const RAMP = [[0, 60], [DIM, 90]];

/** `segs`, or a ramp when an element of `area` px² may not swing that often (SWINGS). Canvases call it with a shape's area. */
export function capSegs(segs, area) {
  const most = SWINGS.find(([largest]) => area <= largest)[1];
  let swings = 0, level = 1;
  for (const [o] of [...segs, [1]]) if (o !== level) { swings++; level = o; }
  return swings > most ? RAMP : segs;
}

function play(el, segs, delay = 0, extra) {
  const box = el.getBoundingClientRect(); // Modified: the cap above, by the element's area
  segs = capSegs(segs, box.width * box.height); // Modified
  const total = segs.reduce((a, s) => a + s[1], 0) || 1;
  let t = 0;
  const frames = segs.map(([o, ms], i) => {
    const f = { opacity: o, offset: t / total, easing: "steps(1, end)", ...extra?.(i) };
    t += ms;
    return f;
  });
  frames.push({ opacity: 1, offset: 1 });
  return el.animate(frames, { duration: total, delay, fill: "backwards" });
}

/**
 * The full strike as [level, ms] steps: blinks, a dim warm-up, then steady.
 * 500–1100ms at tempo 1. Lower tempo (fast scrolling) shortens every step and
 * drops blinks, down to a single quick blink at the floor.
 */
export function strikeSegs(seed, tempo = 1) {
  const r = rng(seed);
  const segs = [[0, 20 + r() * 60]];
  const n = Math.max(tempo < 0.3 ? 0 : 1, Math.round((2 + Math.floor(r() * 3)) * tempo));
  for (let i = 0; i < n; i++) {
    segs.push([r() < 0.55 ? 1 : DIM, 25 + r() * 70]);
    segs.push([0, 35 + r() * 130]);
  }
  segs.push([DIM, 90 + r() * 180], [0, 25 + r() * 45]);
  if (tempo > 0.6 && r() < 0.5) segs.push([1, 40 + r() * 40], [DIM, 30 + r() * 50]);
  return segs.map(([o, ms]) => [o, ms * tempo]);
}

/** A tube's level `ms` into a sequence (0 before it starts, 1 once it's done). For canvases, which can't use Web Animations. */
export function levelAt(segs, ms) {
  if (ms < 0) return 0;
  for (const [o, d] of segs) {
    if (ms < d) return o;
    ms -= d;
  }
  return 1;
}

/** Strike an element. `tint` is held through the strike and dropped when it locks (e.g. `{ color }` for a tube that strikes in colour). */
export function strike(el, seed, delay = 0, tempo = 1, tint) {
  if (reduced()) return el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 200 * tempo, delay, fill: "backwards", easing: "ease-out" });
  return play(el, strikeSegs(seed, tempo), delay, tint && (() => tint));
}

/**
 * Scroll-driven tempo. `speed` is px/ms; normal reading speed keeps the full
 * strike, faster scrolling shortens it toward FLOOR.
 */
const FLOOR = 0.15;
export const tempoFor = (speed) => Math.max(FLOOR, Math.min(1, 1 / (1 + Math.max(0, speed - 0.3) * 2)));

/** Reveal strikes still running, so fast scrolling can hurry them along. */
const running = new Set           ();
export function hurry(tempo) {
  for (const a of running) if (1 / tempo > a.playbackRate) a.updatePlaybackRate(1 / tempo);
}

/** A tube dying for a moment and catching again. About 300ms. */
export function twitch(el, seed) {
  if (reduced()) return null;
  const r = rng(seed);
  const segs = [[0, 30 + r() * 40], [1, 20 + r() * 30], [0, 40 + r() * 60]];
  if (r() < 0.6) segs.push([DIM, 60 + r() * 90], [0, 20 + r() * 30]);
  return play(el, segs);
}

/** The light strike for everyday UI (menus, popovers): two blinks inside 180ms. */
export function blink(el, delay = 0) {
  if (reduced()) return el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 120, delay, fill: "backwards" });
  return play(el, [[0, 20], [1, 35], [0, 40], [DIM, 40], [1, 45]], delay);
}

/** Tube switching off: cut to dim, then dark. Exits are ~20% shorter than entrances. */
export function cut(el) {
  if (reduced()) return el.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 100, fill: "forwards" });
  return el.animate(
    [{ opacity: 1, easing: "steps(1, end)" }, { opacity: DIM, offset: 0.35, easing: "steps(1, end)" }, { opacity: 0, offset: 0.7 }, { opacity: 0 }],
    { duration: 140, fill: "forwards" },
);
}

/** Success: a quick re-strike that lands brighter than steady, then settles. */
export function restrike(el) {
  if (reduced()) return null;
  return play(el, [[1, 30], [0, 50], [1, 40], [DIM, 60], [1, 220]], 0, (i) => ({ filter: i === 4 ? "brightness(1.5)" : "none" }));
}

/** Light every [data-tube] in `scope` in a loose, seeded order. */
export function strikeAll(scope, seed, tempo = 1, spread = 70, tint) {
  const tubes = [...scope.querySelectorAll             ("[data-tube]")];
  const r = rng(seed);
  tubes.forEach((el, i) => {
    const a = strike(el, `${seed}${i}`, (i * spread + r() * 220) * tempo, tempo, tint);
    running.add(a);
    a.finished.catch(() => {}).finally(() => running.delete(a));
  });
}

/**
 * Idle twitches: every 4–9s one lit, on-screen tube flickers. Skips while the
 * tab is hidden. Returns a stop function.
 */
export function idleTwitches(root, pick = "[data-tube]:not(.fl-block):not(.fl-tile)") {
  if (reduced()) return () => {};
  const r = rng("idle");
  let timer = 0, n = 0;
  const next = () => {
    timer = window.setTimeout(() => {
      if (!document.hidden) {
        // Modified: for the page itself (body or html) on screen means in the viewport, not in the whole document.
        const page = root === document.body || root === document.documentElement;
        const frame = page ? { top: 0, bottom: innerHeight } : root.getBoundingClientRect();
        const lit = [...root.querySelectorAll             (pick)].filter((el) => {
          if (el.closest("[data-unlit]") || el.getAnimations().length || el.matches(":hover") || el.contains(document.activeElement)) return false;
          const b = el.getBoundingClientRect();
          return b.width > 0 && b.bottom > frame.top && b.top < frame.bottom;
        });
        // Big display letters are the most tired tubes.
        const big = lit.filter((el) => el.dataset.tube === "big");
        const pool = big.length && r() < 0.6 ? big : lit;
        const el = pool[Math.floor(r() * pool.length)];
        if (el) twitch(el, `tw${n++}`);
      }
      next();
    }, 4000 + r() * 5000);
  };
  next();
  return () => clearTimeout(timer);
}
