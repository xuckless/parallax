// The motion every page in the owner's design shares (docs/site.md): `?tube=`, the nav striking on, the scroll and
// pointer driver over native scroll, sections striking as they first scroll into view (shorter when scrolling fast,
// with a tear), and idle twitches. Ported from the owner's design (site.tsx's Site) @ 8bba8d92.
import { hurry, idleTwitches, strike, strikeAll, tempoFor } from "./flicker.js";
import { driver, tear } from "./fx.js";

/** Starts the page's motion. `twitchy` picks the tubes idle twitches may pick. Returns the driver and the tube. */
export function page(twitchy) {
  // `?tube=RRGGBB` swaps the tube colour (the design's option).
  const asked = new URLSearchParams(location.search).get("tube");
  const tube = asked && /^[0-9a-f]{6}$/i.test(asked) ? `#${asked}` : "#FF4A1C";
  const root = document.documentElement;
  root.style.setProperty("--tube", tube);
  const tint = { color: tube };

  document.querySelectorAll(".home-top [data-tube]").forEach((t, i) => strike(t, `nav${i}`, 150 + i * 90, 1, tint));
  const drv = driver(root, document.scrollingElement, (v) => hurry(tempoFor(v)));

  // Sections stay dark until they first scroll into view. Fast scrollers get shorter strikes.
  const secs = [...document.querySelectorAll(".px-section")];
  secs.forEach((s) => s.setAttribute("data-unlit", ""));
  const io = new IntersectionObserver((es) => {
    for (const e of es) {
      if (!e.isIntersecting) continue;
      const s = e.target, tempo = tempoFor(drv.speed());
      s.removeAttribute("data-unlit");
      strikeAll(s, s.id, tempo, 60, tint);
      if (tempo > 0.5) setTimeout(() => tear(s.querySelector("h2"), s.id), 650);
      io.unobserve(s);
    }
  }, { threshold: 0.12 });
  secs.forEach((s) => io.observe(s));
  idleTwitches(document.body, twitchy);
  document.fonts?.ready.then(drv.measure);
  return { drv, tube, tint };
}

/** Wires a toggle (`data-appearance-for="<island id>"`) to flip that island between dark and light. */
export function appearanceToggles(scope = document) {
  for (const button of scope.querySelectorAll("[data-appearance-for]")) {
    const island = document.getElementById(button.dataset.appearanceFor);
    button.addEventListener("click", () => {
      const on = button.getAttribute("aria-pressed") !== "true";
      button.setAttribute("aria-pressed", String(on));
      button.textContent = on ? "Dark" : "Light";
      island.dataset.appearance = on ? "dark" : "light";
    });
  }
}
