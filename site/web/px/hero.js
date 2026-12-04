// Ported from the owner's design (hero.ts) @ 8bba8d92: TypeScript with its types erased, otherwise as written.
/**
 * The hero canvas: platform logos strike on at different depths, then each
 * silhouette travels an arc and folds into a bar of the mark. Once locked, the
 * camera swings round to show the outlined copies standing behind it.
 * Also used locked (no intro) for the Parallax demo.
 */
import { DIM, capSegs, levelAt, rng, strikeSegs } from "./flicker.js";
import { BARS, VALUES } from "./brand.js";
import { LOGOS } from "./logos.js";

/**
 * @typedef {object} HeroOpts
 * @property {string} tube
 * @property {"intro" | "locked"} mode "intro" plays logos → mark. "locked" starts as the finished mark.
 * @property {number} hold How long the mark holds before it breaks back into logos. 0 holds for good.
 * @property {boolean} [wide] Logos always scatter over the whole stage (wallpaper). Otherwise only the first time, then they stay near the mark.
 * @property {(w: number, h: number) => { cx: number, cy: number, size: number, top: number, bottom: number }} layout Where the mark sits, how big it is, and how much of the stage is covered top and bottom.
 * @property {() => { x: number, y: number }} [pointer]
 * @property {() => number} [scroll] Scroll progress, 0 at rest and 1 after one stage height.
 * @property {() => number} [depth] Gap between the copies behind the mark, in px on a 500px mark.
 * @property {() => void} [onLock]
 * @property {() => void} [onRelease]
 */

const IN = 1500, HOLD = 2300, MOVE = 820, GAP = 70, MORPH = MOVE + GAP * (LOGOS.length - 1), UNLOCK = 650, SWING = 1400;
const TWITCH = [[0, 40], [1, 30], [0, 60], [DIM, 80], [0, 25]];
// Where logos wait, as fractions of the free half-width and half-height.
const SLOTS = [[-0.76, -0.5], [-0.36, 0.56], [0.04, -0.6], [0.44, 0.6], [0.78, -0.3]];
const Z = [60, -60, -220, -300, -460];

const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
const ease = (x) => (x <= 0 ? 0 : x >= 1 ? 1 : x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
const easeOut = (x) => 1 - Math.pow(1 - clamp(x), 3);
const mix = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
const total = (s) => s.reduce((a, x) => a + x[1], 0);

/** `n` points round a quad, with a point on every corner. */
function ringOf(q, n) {
  const len = q.map((a, i) => Math.hypot(q[(i + 1) % 4][0] - a[0], q[(i + 1) % 4][1] - a[1]));
  const sum = len.reduce((a, b) => a + b, 0);
  const cnt = len.map((l) => Math.max(1, Math.round((n * l) / sum)));
  cnt[cnt.indexOf(Math.max(...cnt))] += n - cnt.reduce((a, b) => a + b, 0);
  return q.flatMap((a, i) => Array.from({ length: cnt[i] }, (_, k) => mix(a, q[(i + 1) % 4], k / cnt[i])));
}

/** Reorder `src` so point i is the natural partner of `dst[i]`: same winding, least total travel. */
function align(src, dst) {
  const area = (p) => p.reduce((a, q, i) => a + q[0] * p[(i + 1) % p.length][1] - p[(i + 1) % p.length][0] * q[1], 0);
  const s = area(src) * area(dst) < 0 ? [...src].reverse() : src;
  const norm = (p) => {
    const xs = p.map((q) => q[0]), ys = p.map((q) => q[1]);
    const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys), k = 1 / Math.max(x1 - x0, y1 - y0);
    return p.map(([x, y]) => [(x - (x0 + x1) / 2) * k, (y - (y0 + y1) / 2) * k]);
  };
  const a = norm(s), b = norm(dst), n = s.length;
  let best = 0, least = Infinity;
  for (let k = 0; k < n; k++) {
    let d = 0;
    for (let i = 0; i < n; i++) d += (a[(i + k) % n][0] - b[i][0]) ** 2 + (a[(i + k) % n][1] - b[i][1]) ** 2;
    if (d < least) { least = d; best = k; }
  }
  return s.map((_, i) => s[(i + best) % n]);
}

const centred = BARS.map((b) => b.pts.map(([x, y]) => [x - 60, y - 60]));
const glyphs = () => LOGOS.map((l) => new Path2D(l.d));
// Every silhouette ring, paired with the bar (or slice of a bar) it becomes.
const PIECES = LOGOS.flatMap((l, li) => l.rings.map((flat, ri) => {
  const src = [];
  for (let i = 0; i < flat.length; i += 2) src.push([flat[i] - 12, flat[i + 1] - 12]);
  let q = centred[l.bar];
  if (l.stack) {
    const k = l.rings.length, t1 = 1 - ri / k, t0 = 1 - (ri + 1) / k;
    q = [mix(q[0], q[3], t0), mix(q[1], q[2], t0), mix(q[1], q[2], t1), mix(q[0], q[3], t1)];
  }
  const dst = ringOf(q, src.length);
  return { li, src: align(src, dst), dst };
}));

/** @param {HTMLElement} target @param {HeroOpts} o */
export function hero(target, o) {
  const canvas = document.createElement("canvas");
  canvas.style.cssText = "position:absolute;inset:0;width:100%;height:100%;display:block";
  canvas.setAttribute("aria-hidden", "true");
  target.append(canvas);
  const ctx = canvas.getContext("2d");
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const paths = glyphs();
  const idle = rng("idle");

  let w = 0, h = 0, L = o.layout(1, 1), dirty = true, seen = true;
  let phase = o.mode === "locked" || still ? "locked" : "in";
  let clock = 0, t0 = phase === "locked" ? -1e5 : 0, cycle = 0;
  let spots = place(0);
  let idleAt = 1e5 + 2500, idleKind = 0, idleBar = 0;
  const ptr = { x: 0, y: 0 };
  const cams = [];
  const inSegs = LOGOS.map((_, i) => strikeSegs(`logo${i}`, 0.8));
  const copySegs = [1, 2, 3].map((k) => strikeSegs(`copy${k}`, 0.7));

  function place(c) {
    const r = rng(`cycle${c}`);
    const order = SLOTS.map((_, i) => i).sort(() => r() - 0.5);
    return LOGOS.map((_, i) => ({ x: SLOTS[order[i]][0] + (r() - 0.5) * 0.12, y: SLOTS[order[i]][1] + (r() - 0.5) * 0.12, side: r() < 0.5 ? -1 : 1 }));
  }
  const go = (p) => { phase = p; t0 = clock; };

  const ro = new ResizeObserver(() => {
    const dpr = Math.min(2, devicePixelRatio);
    w = target.clientWidth; h = target.clientHeight;
    canvas.width = w * dpr; canvas.height = h * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    L = o.layout(w, h);
    dirty = true;
    wake(); // Modified
  });
  ro.observe(target);
  const io = new IntersectionObserver((es) => { seen = es[es.length - 1].isIntersecting; wake(); }); // Modified: wake()
  io.observe(target);

  function frame(dt) {
    clock += dt;
    let t = clock - t0;
    if (phase === "in" && t >= IN) go("morph");
    else if (phase === "hold" && t >= HOLD) go("morph");
    else if (phase === "morph" && t >= MORPH) { go("locked"); idleAt = 2600 + idle() * 3000; o.onLock?.(); }
    else if (phase === "locked" && o.hold && t >= o.hold) { go("unlock"); o.onRelease?.(); }
    else if (phase === "unlock" && t >= UNLOCK) { cycle++; spots = place(cycle); go("explode"); }
    else if (phase === "explode" && t >= MORPH) go("hold");
    t = clock - t0;

    const S = L.size / 120, k = L.size / 500, D = L.size * 3;
    const sp = still ? 0 : clamp(o.scroll?.() ?? 0, 0, 1.5);
    const want = still ? { x: 0, y: 0 } : o.pointer?.() ?? { x: 0, y: 0 };
    ptr.x += (want.x - ptr.x) * 0.07; ptr.y += (want.y - ptr.y) * 0.07;
    const ox = L.cx, oy = L.cy + sp * h * 0.3;

    // The camera faces the logos square on, and swings to a three-quarter view once the mark has locked.
    const turn = phase === "locked" ? ease(t / SWING) : phase === "unlock" ? 1 - ease(t / UNLOCK) : 0;
    const drift = still ? 0 : Math.sin(clock / 2300) * 0.04;
    const cam = {
      yaw: turn * (w < 700 ? -0.34 : -0.44) + ptr.x * 0.17 + drift - sp * 0.3 * turn,
      pitch: turn * 0.12 - ptr.y * 0.11 + drift * 0.4,
    };
    cams.push(cam);
    if (cams.length > 14) cams.shift();

    const project = (x, y, z, c = cam) => {
      const cy = Math.cos(c.yaw), sy = Math.sin(c.yaw), cp = Math.cos(c.pitch), sn = Math.sin(c.pitch);
      const x1 = x * cy + z * sy, z1 = -x * sy + z * cy;
      const y1 = y * cp - z1 * sn, z2 = y * sn + z1 * cp;
      const f = D / (D - z2);
      return [ox + x1 * f, oy + y1 * f];
    };
    const trace = (pts) => {
      ctx.beginPath();
      pts.forEach((p, i) => (i ? ctx.lineTo(p[0], p[1]) : ctx.moveTo(p[0], p[1])));
      ctx.closePath();
    };

    ctx.clearRect(0, 0, w, h);
    ctx.globalAlpha = 1;

    if (phase === "locked" || phase === "unlock") {
      const pop = phase === "locked" && t < 140 ? 0.92 + 0.08 * easeOut(t / 140) : 1;
      const gap = (o.depth?.() ?? 160) * k * (1 + sp * 0.8);
      const bar = (b, z, c = cam, scale = pop) => centred[b].map(([x, y]) => project(x * S * scale, y * S * scale, z, c));

      // The copies behind: outlines, one value darker each step back.
      for (let n = 3; n >= 1; n--) {
        const lit = phase === "unlock" ? (t < 70 * n ? DIM : 0) : levelAt(copySegs[n - 1], t - 320 - n * 170);
        if (!lit) continue;
        ctx.globalAlpha = lit;
        ctx.strokeStyle = n === 1 ? VALUES[2] : VALUES[3];
        ctx.lineWidth = Math.max(1, 1.6 * k);
        for (let b = 2; b >= 0; b--) { trace(bar(b, -gap * n, cam, 1)); ctx.stroke(); }
        if (L.size > 300) {
          const at = project(centred[0][0][0] * S, centred[0][0][1] * S + 6 + n * 16, -gap * n);
          ctx.fillStyle = VALUES[2];
          // Modified: the site ships Geist under that name.
          ctx.font = `500 ${L.size > 320 ? 13 : 11}px "Geist", sans-serif`;
          ctx.fillText(`Z-${Math.round((gap * n) / k)}`, at[0], at[1]);
        }
      }
      ctx.globalAlpha = 1;

      // Echoes: where the mark was a moment ago, in darker values.
      [12, 6].forEach((back, e) => {
        const old = cams[cams.length - 1 - back];
        if (!old || Math.abs(old.yaw - cam.yaw) + Math.abs(old.pitch - cam.pitch) < 0.006) return;
        ctx.fillStyle = VALUES[e ? 2 : 3];
        for (let b = 2; b >= 0; b--) { trace(bar(b, 0, old)); ctx.fill(); }
      });

      // An idle event: one bar twitches, or the mark tears.
      if (phase === "locked" && !still && t > idleAt + 400) {
        idleAt = t + 3500 + idle() * 4500; idleKind ^= 1; idleBar = Math.floor(idle() * 3);
      }
      const since = t - idleAt;
      const mark = () => {
        for (let b = 2; b >= 0; b--) {
          ctx.globalAlpha = phase === "locked" && idleKind && b === idleBar && since >= 0 ? levelAt(TWITCH, since) : 1;
          if (!ctx.globalAlpha) continue;
          ctx.fillStyle = VALUES[BARS[b].value];
          trace(bar(b, 0)); ctx.fill();
        }
        ctx.globalAlpha = 1;
      };
      mark();
      const tearing = phase === "locked" && !still && (t < 170 || (!idleKind && since >= 0 && since < 160));
      if (tearing) {
        const r = rng(`slice${Math.floor(t / 45)}`);
        for (let i = 0; i < 2; i++) {
          const y = oy - L.size * 0.45 + r() * L.size * 0.8, bh = L.size * (0.04 + r() * 0.1), dx = (r() - 0.5) * L.size * 0.24;
          ctx.save();
          ctx.beginPath(); ctx.rect(0, y, w, bh); ctx.clip();
          ctx.clearRect(0, y, w, bh);
          ctx.translate(dx, 0);
          mark();
          ctx.restore();
        }
      }
      // The impact: two thin bands in the tube colour, for two frames.
      if (phase === "locked" && !still && t < 90 && o.mode === "intro") {
        const r = rng(`tear${cycle}${t < 45 ? "a" : "b"}`);
        ctx.fillStyle = o.tube;
        for (let i = 0; i < 2; i++) ctx.fillRect(0, oy + (r() - 0.5) * L.size * 1.1, w, 2 + r() * 7);
      }
    } else {
      const wide = o.wide || cycle === 0;
      const size = clamp(Math.min(w, h) * 0.16, 56, 140), ls = size / 24;
      const midY = (L.top + h - L.bottom) / 2, halfH = (h - L.top - L.bottom) / 2;
      const home = LOGOS.map((_, i) => {
        const s = spots[i];
        const x = wide ? w / 2 + s.x * (w / 2 - size * 0.7) : clamp(L.cx + s.x * L.size * 1.05, size * 0.7, w - size * 0.7);
        const y = wide ? midY + s.y * (halfH - size * 0.7) : clamp(L.cy + s.y * L.size * 0.8, L.top + size * 0.7, h - L.bottom - size * 0.7);
        return [x - L.cx, y - L.cy, Z[i] * k];
      });
      // Morph progress of logo i at time `at`: 0 is the logo, 1 is its bar.
      const prog = (i, at) =>
        phase === "morph" ? ease((at - i * GAP) / MOVE) : phase === "explode" ? 1 - ease((at - (LOGOS.length - 1 - i) * GAP) / MOVE) : 0;
      const shape = (pc, p) => {
        const [hx, hy, hz] = home[pc.li], arc = Math.sin(Math.PI * p) * Math.hypot(hx, hy) * 0.2 * spots[pc.li].side;
        const len = Math.hypot(hx, hy) || 1, ax = (-hy / len) * arc, ay = (hx / len) * arc;
        return pc.src.map((a, n) => project(
          (a[0] * ls + hx) * (1 - p) + pc.dst[n][0] * S * p + ax,
          (a[1] * ls + hy) * (1 - p) + pc.dst[n][1] * S * p + ay,
          hz * (1 - p),
));
      };
      const glyph = (i, colour, dx = 0) => {
        const [hx, hy, hz] = home[i], at = project(hx, hy, hz), f = (D / (D - hz)) * ls;
        ctx.save();
        ctx.translate(at[0] + dx, at[1]);
        ctx.scale(f * Math.cos(cam.yaw), f * Math.cos(cam.pitch));
        ctx.translate(-12, -12);
        ctx.fillStyle = colour;
        ctx.fill(paths[i]);
        ctx.restore();
        return at;
      };

      for (let i = LOGOS.length - 1; i >= 0; i--) {
        const bar = LOGOS[i].bar, near = bar, far = BARS[bar].value;
        const local = phase === "morph" ? t - i * GAP : phase === "explode" ? MORPH - t - i * GAP : -1;
        const p = prog(i, t);
        if (p <= 0 || (local >= 0 && local < 110)) {
          // Still a logo. It strikes on in the tube colour, and tears as it lets go.
          const ms = t - 120 - i * 110;
          const lit = phase === "in" ? levelAt(capSegs(inSegs[i], size * size), ms) : 1; // Modified: flash cap (flicker.js)
          if (!lit) continue;
          ctx.globalAlpha = lit;
          const at = glyph(i, phase === "in" && ms < total(inSegs[i]) ? o.tube : VALUES[near]);
          ctx.globalAlpha = 1;
          if (local >= 0 && local < 110) {
            const r = rng(`let${i}${Math.floor(local / 40)}`);
            for (let n = 0; n < 2; n++) {
              const y = at[1] - size / 2 + r() * size * 0.8, bh = size * (0.08 + r() * 0.14);
              ctx.save();
              ctx.beginPath(); ctx.rect(at[0] - size * 1.5, y, size * 3, bh); ctx.clip();
              ctx.clearRect(at[0] - size * 1.5, y, size * 3, bh);
              glyph(i, n ? VALUES[near] : o.tube, (r() - 0.5) * size * 0.7);
              ctx.restore();
            }
          }
          continue;
        }
        // In flight: two echoes behind, each a value darker, then the shape itself.
        const value = p < 0.5 ? near : far;
        for (const [lag, step] of [[120, 2], [60, 1]]) {
          const q = prog(i, t - lag);
          if (Math.abs(q - p) < 0.004) continue;
          ctx.fillStyle = VALUES[Math.min(4, value + step)];
          for (const pc of PIECES) if (pc.li === i) { trace(shape(pc, q)); ctx.fill(); }
        }
        ctx.fillStyle = VALUES[value];
        for (const pc of PIECES) if (pc.li === i) { trace(shape(pc, p)); ctx.fill(); }
      }
    }
  }

  // Modified: the loop schedules a frame only while the stage is seen in a shown tab and moving; offscreen, hidden or
  // under reduced motion (which draws once per wake) it stops, and wake() starts it again.
  let raf = 0, last = 0;
  const tick = (now) => {
    raf = 0; // Modified
    const dt = Math.min(50, now - (last || now));
    last = now;
    if (document.hidden || !seen || !w) { last = 0; return; } // Modified: stop, wake() resumes
    if (!(still && !dirty)) { dirty = false; frame(dt); } // Modified
    if (!still) raf = requestAnimationFrame(tick); // Modified
  };
  const wake = () => { if (!raf) raf = requestAnimationFrame(tick); }; // Modified
  document.addEventListener("visibilitychange", wake); // Modified
  wake(); // Modified
  // With reduced motion there's no intro, so the mark counts as locked from the first frame.
  if (still && o.mode === "intro") requestAnimationFrame(() => o.onLock?.());

  return {
    /** Jump straight to the locked mark (the visitor is already scrolling). */
    skip() {
      if (cycle === 0 && (phase === "in" || phase === "morph")) { go("locked"); o.onLock?.(); }
    },
    stop() {
      cancelAnimationFrame(raf);
      document.removeEventListener("visibilitychange", wake); // Modified
      ro.disconnect(); io.disconnect();
      canvas.remove();
    },
  };
}
