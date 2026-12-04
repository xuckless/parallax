// Parallax docs: copy buttons, the phone nav, and the live demos (docs/docs-site.md). No framework.

for (const button of document.querySelectorAll(".code .copy")) {
  button.addEventListener("click", async () => {
    const code = button.parentElement.querySelector("code").innerText;
    try {
      await navigator.clipboard.writeText(code);
      button.textContent = "Copied";
    } catch {
      button.textContent = "Select and copy";
    }
    setTimeout(() => (button.textContent = "Copy"), 1500);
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

// Demos: one wasm instance (guide-demos) and one GPUI window for the page. The window's canvas lives in the demo
// most in view; the others wait idle behind "Run the live demo" (a click moves the canvas there). The bundle loads
// only when a demo comes near the viewport.
const demos = [...document.querySelectorAll("parallax-demo")];
if (demos.length > 0) {
  let bundle = null; // Promise of the module, once loading started.
  let live = null; // The element holding the canvas.
  const ratios = new Map(demos.map((demo) => [demo, 0]));

  const load = () =>
    (bundle ??= import("./pkg/guide_demos.js").then(async (module) => {
      await module.default();
      return module;
    }));

  const show = async (demo) => {
    if (demo === live) return;
    try {
      const module = await load();
      module.mount(demo.dataset.demo, demo);
      live?.removeAttribute("data-live");
      live = demo;
      demo.setAttribute("data-live", "");
    } catch (error) {
      console.warn("Parallax demo could not start:", error);
      demo.querySelector(".demo-idle").textContent = "This browser cannot run the live demo (needs WebGPU or WebGL2).";
    }
  };

  const mostVisible = () => {
    let best = null;
    for (const [demo, ratio] of ratios) if (ratio > 0 && (!best || ratio > ratios.get(best))) best = demo;
    return best;
  };

  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) ratios.set(entry.target, entry.intersectionRatio);
      const best = mostVisible();
      // Keep the live demo while it is still on screen: switching under the reader's pointer would lose their place.
      if (best && !(live && ratios.get(live) > 0.5)) show(best);
    },
    { rootMargin: "200px 0px", threshold: [0, 0.25, 0.5, 0.75, 1] },
  );
  for (const demo of demos) {
    observer.observe(demo);
    demo.querySelector(".demo-idle").addEventListener("click", () => show(demo));
  }
}
