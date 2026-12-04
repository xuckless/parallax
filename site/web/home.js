// The homepage's hero, viewpoints and islands (docs/site.md). Ported from the owner's design (site.tsx: Site,
// Viewpoints) @ 8bba8d92, with one deliberate change: the page scrolls natively (owner rule), so the driver reads the
// page's own scroll (px/page.js) and `#` links are plain anchors, where the design ran a heavy smooth scroll of its own.
import { blink, strikeAll } from "./px/flicker.js";
import { afterimage, tear } from "./px/fx.js";
import { hero } from "./px/hero.js";
import { appearanceToggles, page } from "./px/page.js";
import { islands } from "./docs/islands.js";

const { drv, tube, tint } = page("h1 [data-tube], h2[data-tube], .home-top [data-tube], .plat-name");

// The hero copy stays dark until the mark locks.
const top = document.querySelector(".hero");
let lit = false;
const h = hero(document.getElementById("hero-stage"), {
  tube, mode: "intro", hold: 14000,
  layout: (w, ht) => {
    const free = ht - 56;
    return w < 820
      ? { cx: w * 0.46, cy: free * 0.29, size: Math.min(w * 0.6, free * 0.36), top: 0, bottom: 56 }
      : { cx: w * 0.71, cy: free * 0.47, size: Math.min(free * 0.6, w * 0.33), top: 0, bottom: 56 };
  },
  pointer: () => drv.pointer,
  scroll: drv.scroll,
  onLock: () => {
    if (lit) return;
    lit = true;
    top.removeAttribute("data-unlit");
    strikeAll(top, "hero", 1, 90, tint);
    setTimeout(() => tear(top.querySelector("h1")), 60);
  },
});
addEventListener("scroll", () => { if (scrollY > 30) h.skip(); }, { passive: true });

// One scene, many viewpoints: the layer you point at or focus comes forward, its plane blinks.
const layers = [...document.querySelectorAll(".layers li")];
const planes = [...document.querySelectorAll(".rig .pl")];
const pick = (i) => {
  if (layers[i].classList.contains("hot")) return;
  layers.forEach((l, k) => l.classList.toggle("hot", k === i));
  planes.forEach((p, k) => p.classList.toggle("hot", k === i));
  blink(planes[i]);
};
layers.forEach((l, i) => { l.addEventListener("pointerenter", () => pick(i)); l.addEventListener("focus", () => pick(i)); });

// Islands. Every control below changes an island's attributes; islands.js remounts it.
islands();

// Every platform: pointing at, focusing or tapping a platform re-skins the live card in that platform's look.
const platIsland = document.getElementById("plat-island");
const platLabel = document.getElementById("plat-look");
const plats = [...document.querySelectorAll(".plat")];
let skin = 0;
const reskin = (button) => {
  if (button.getAttribute("aria-pressed") === "true") return;
  plats.forEach((p) => p.setAttribute("aria-pressed", String(p === button)));
  blink(button.firstElementChild);
  // A pointer sweeping down the list settles before the island re-themes.
  clearTimeout(skin);
  skin = setTimeout(() => {
    platIsland.dataset.look = button.dataset.look;
    afterimage(platLabel);
    platLabel.textContent = button.dataset.label;
  }, 90);
};
for (const p of plats) for (const kind of ["pointerenter", "focus", "click"]) p.addEventListener(kind, () => reskin(p));

// Write it once: a look and light or dark for the island running the sample.
const codeIsland = document.getElementById("code-island");
document.getElementById("code-look").addEventListener("change", (e) => { codeIsland.dataset.look = e.target.value; });
appearanceToggles();

// What's in the box: tabs pick the island's demo (arrow keys move between them, as a tablist does).
const tabs = [...document.querySelectorAll(".tabs [role=tab]")];
const boxIsland = document.getElementById("box-island");
const note = document.getElementById("box-note");
const choose = (tab) => {
  tabs.forEach((t) => { t.setAttribute("aria-selected", String(t === tab)); t.tabIndex = t === tab ? 0 : -1; });
  boxIsland.setAttribute("aria-labelledby", tab.id);
  boxIsland.setAttribute("demo", tab.dataset.demo);
  afterimage(note);
  note.textContent = tab.dataset.note;
};
tabs.forEach((t, i) => {
  t.tabIndex = i ? -1 : 0;
  t.addEventListener("click", () => choose(t));
  t.addEventListener("keydown", (e) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!step) return;
    const next = tabs[(i + step + tabs.length) % tabs.length];
    next.focus();
    choose(next);
  });
});
document.documentElement.classList.add("px-ran"); // the inline fail-safe in the page waits for this
