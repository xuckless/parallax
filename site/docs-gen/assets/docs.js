// Parallax docs: copy buttons, the phone nav, and the live demos (docs/docs-site.md). No framework.

import { islands } from "./islands.js";

for (const button of document.querySelectorAll(".code .copy")) {
  button.addEventListener("click", async () => {
    const code = button.parentElement.querySelector("code").innerText;
    try {
      await navigator.clipboard.writeText(code);
      button.textContent = "Copied";
      button.setAttribute("data-done", "");
    } catch {
      button.textContent = "Select and copy";
    }
    setTimeout(() => {
      button.textContent = "Copy";
      button.removeAttribute("data-done");
    }, 1500);
  });
}

// The phone nav: one state, "closed" or "open". The button toggles it; a tap outside it, Escape or a picked link
// closes it. aria-expanded and the .open class follow the state, set in one place.
const menu = document.querySelector(".menu");
const toc = document.getElementById("toc");
if (menu && toc) {
  let state = "closed";
  const set = (next) => {
    state = next;
    toc.classList.toggle("open", state === "open");
    menu.setAttribute("aria-expanded", String(state === "open"));
  };
  menu.addEventListener("click", () => set(state === "open" ? "closed" : "open"));
  document.addEventListener("click", (event) => {
    if (state === "open" && !toc.contains(event.target) && !menu.contains(event.target)) set("closed");
  });
  document.addEventListener("keydown", (event) => {
    if (state === "open" && event.key === "Escape") {
      set("closed");
      menu.focus();
    }
  });
  toc.addEventListener("click", (event) => event.target.closest("a") && set("closed"));
}

// Live demos: islands.js mounts them as they near the viewport.
islands();
