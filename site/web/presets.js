// Meet the presets (docs/site.md): a local preview page, not deployed. The design's motion (px/page.js), one island
// per look, a compare island and the 0.6.1 widget gallery; every control only sets island attributes (islands.js).
import { afterimage } from "./px/fx.js";
import { appearanceToggles, page } from "./px/page.js";
import { islands } from "./docs/islands.js";

page("h1[data-tube], h2[data-tube], .home-top [data-tube]");
islands();
appearanceToggles();

// Compare: one radio group picks the island's look.
const compare = document.getElementById("compare-island");
const radios = [...document.querySelectorAll("[data-compare]")];
for (const radio of radios) {
  radio.addEventListener("click", () => {
    radios.forEach((r) => r.setAttribute("aria-checked", String(r === radio)));
    compare.dataset.look = radio.dataset.compare;
  });
}

// The gallery: each widget's own look select.
for (const select of document.querySelectorAll("[data-look-for]")) {
  const island = document.getElementById(select.dataset.lookFor);
  select.addEventListener("change", () => { island.dataset.look = select.value; });
}

// Tokens as HTML, from looks.json (guide-demos' look_tokens example, written by scripts/gallery-preview.sh): the
// colours as swatches, then radii, control height and type. Rows: (label, path in a look's object) → one <dt>/<dd>.
const COLOURS = ["background", "foreground", "surface", "primary", "secondary", "accent", "muted", "border", "danger", "ring"];
const ROWS = [
  ["Radius", (t) => Object.entries(t.radius).map(([k, v]) => `${k} ${v}`).join(" · ")],
  ["Control height", (t) => t["control-height"]],
  ["Font", (t) => t["font-family"] ?? "the platform's"],
  ["Type", (t) => Object.entries(t["font-size"] ?? {}).map(([k, v]) => `${k} ${v}`).join(" · ")],
];
const esc = (text) => String(text).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
fetch("looks.json")
  .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
  .then((looks) => {
    for (const list of document.querySelectorAll("[data-tokens]")) {
      const look = looks[list.dataset.tokens];
      if (!look) continue;
      const swatches = (t) => COLOURS.map((c) => `<span class="swatch" style="--c:${esc(t.colors[c])}" title="${c} ${esc(t.colors[c])}"><i></i>${c}</span>`).join("");
      afterimage(list);
      list.innerHTML = ["dark", "light"].map((mode) => `<dt>${mode === "dark" ? "Dark" : "Light"}</dt><dd class="swatches">${swatches(look[mode])}</dd>`).join("")
        + ROWS.map(([label, read]) => `<dt>${label}</dt><dd>${esc(read(look.dark))}</dd>`).join("");
    }
  })
  .catch((error) => console.warn("Parallax presets: no looks.json (run scripts/gallery-preview.sh):", error));
document.documentElement.classList.add("px-ran"); // the inline fail-safe in the page waits for this
