import { every } from "@utils/preview";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import type Lenis from "lenis";
import { blink, cut, hurry, idleTwitches, restrike, rng, strike, strikeAll, tempoFor, twitch } from "../flicker-load/flicker";
import { heavyScroll } from "../flicker-load/scroll";
import { Mark, Wordmark } from "./brand";
import { afterimage, driver, fly, tear } from "./fx";
import { hero } from "./hero";
import { LOGOS } from "./logos";
import { Dropdown, Slider, Switch, Tabs } from "./ui";

const GH = "https://github.com/xuckless/parallax";
const NAV = [
  { value: "platforms", label: "Platforms" },
  { value: "viewpoints", label: "How it works" },
  { value: "code", label: "Code" },
  { value: "features", label: "Features" },
];
const TICKER = ["Desktop", "iOS", "Android", "Web", "Touch", "Apache 2.0", "Rust", "GPUI"];
const PLATFORMS = [
  { name: "Desktop", look: "laptop-liquid27", logos: ["apple", "windows", "linux"], sub: "macOS, Windows, Linux", text: "GPUI's home ground. Upstream, as it ships." },
  { name: "iOS", look: "liquid27", logos: ["apple"], sub: "iPhone, iPad", text: "Upstream's Metal renderer, gpui_apple." },
  { name: "Android", look: "matter", logos: ["android"], sub: "Phones, tablets", text: "A new backend on gpui_wgpu: Vulkan, with a GL fallback." },
  { name: "Web", look: "neutral", logos: ["wasm"], sub: "WebAssembly", text: "gpui_web on WebGPU, with a WebGL2 fallback." },
  { name: "Touch", look: "doors11", logos: ["touch"], sub: "Touchscreen laptops", text: "Desktop touch, added as small, gated patches." },
];
const LAYERS = [
  { name: "Your app", text: "Plain GPUI views and elements. No platform code." },
  { name: "GPUI", text: "Upstream wherever it already works: desktop, iOS, gestures, the web." },
  { name: "Parallax", text: "Add-on crates for the gaps: Android, desktop touch, accessibility adapters, lifecycle and mobile build tooling." },
  { name: "Renderers", text: "Upstream only. Metal, Vulkan and WebGPU, with GL and WebGL2 to fall back on." },
];
const FEATURES = [
  { tab: "Glass", demo: "home_glass", look: "liquid27", note: "Drag the glass panel over the moving stripes: it refracts what is behind it, one shader with a row of parameters per look." },
  { tab: "Motion", demo: "home_motion", look: "matter", note: "Fling the sheet and flick the carousel: retargetable springs, Flutter's page physics." },
  { tab: "Widgets", demo: "home_widgets", look: "matter", note: "New in 0.6.1: the time dial, button group and floating toolbar, each a theme given as data." },
];
const BOX = [
  { name: "Five looks", text: "Liquid27, Laptop Liquid27, Doors11, Matter and Donux: each a theme given as data over the same widgets. Change the look, keep the app." },
  { name: "HDR", text: "Opt a window into a float surface and fills can pass SDR white: EDR on Apple, extended sRGB on Vulkan and WebGPU, scRGB on Direct3D 11." },
  { name: "Native UI", text: "The OS's own alerts, action sheets, menus, date pickers and share sheets: one call each, the same on every OS." },
  { name: "Accessibility", text: "A live accessibility tree on every target, and a semantics DOM on the web for apps drawn on a canvas." },
  { name: "One CLI", text: "parallax.toml in; Xcode and Gradle projects, packages and a static web build out. cargo parallax run android, ios, web or your desktop." },
];
const DEVICES = [
  { tab: "Phone", runs: "iOS, Android" },
  { tab: "Laptop", runs: "macOS, Windows, Linux, touch" },
  { tab: "Browser", runs: "Web, WebAssembly" },
];
const CODE = `use gpui::{div, prelude::*, App, Application, Context, Window, WindowOptions};

struct Hello;

impl Render for Hello {
    fn render(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child("Hello, World!")
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hello))
            .unwrap();
    });
}`;
const WORDS = ["Desktop", "iOS", "Android", "Web", "Touch"];
const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
const clear = (el: Element) => el.getAnimations().forEach((a) => a.cancel());

function Logo({ id, size = 34 }: { id: string; size?: number }) {
  if (id === "touch") {
    // The brand's own glyph: touch has no company mark.
    return (
      <svg viewBox="0 0 96 96" width={size} height={size} role="img" aria-label="Touch" fill="currentColor" fill-rule="evenodd">
        <path d="M12 12H84V64H12ZM19 19V57H77V19ZM2 68H94V78H2ZM34 24H62V52H34ZM38 28V48H58V28ZM44 34H52V42H44Z" />
      </svg>
    );
  }
  const l = LOGOS.find((x) => x.id === id)!;
  return <svg viewBox="0 0 24 24" width={size} height={size} role="img" aria-label={l.name} fill="currentColor"><path d={l.d} /></svg>;
}

/** Light the wordmark letter by letter, in a seeded shuffle. */
function strikeWord(el: Element, seed: string, tint?: Keyframe) {
  const letters = [...el.querySelectorAll("[data-tube]")], r = rng(seed);
  letters.map((_, i) => i).sort(() => r() - 0.5).forEach((li, k) => { clear(letters[li]); strike(letters[li], `${seed}${li}`, k * 90 + r() * 80, 1, tint); });
}

/** Wallpaper and gallery preview: the hero loop on its own, with the wordmark under the mark. */
export function Wall({ tube, preview }: { tube: string; preview: boolean }) {
  const root = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const word = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = root.current!, wd = word.current!;
    const ptr = { x: 0, y: 0 };
    const move = (e: PointerEvent) => { const b = el.getBoundingClientRect(); ptr.x = ((e.clientX - b.left) / b.width) * 2 - 1; ptr.y = ((e.clientY - b.top) / b.height) * 2 - 1; };
    el.addEventListener("pointermove", move);
    let n = 0;
    const h = hero(stage.current!, {
      tube, mode: "intro", wide: true, hold: preview ? 4200 : 8000,
      layout: (w, ht) => {
        const size = Math.min(ht * 0.42, w * 0.4);
        el.style.setProperty("--word-top", `${ht * 0.43 + size * 0.5 + ht * 0.05}px`);
        el.style.setProperty("--word-h", `${Math.max(14, size * 0.11)}px`);
        return { cx: w / 2, cy: ht * 0.43, size, top: 0, bottom: 0 };
      },
      pointer: () => ptr,
      onLock: () => { wd.removeAttribute("data-unlit"); strikeWord(wd, `w${n++}`, { color: tube }); },
      onRelease: () => wd.querySelectorAll("[data-tube]").forEach((l) => { clear(l); cut(l); }),
    });
    return () => { h.stop(); el.removeEventListener("pointermove", move); };
  }, []);
  return (
    <div ref={root} class="px px-wall" style={{ "--tube": tube }}>
      <div ref={stage} class="px-stage" />
      <div ref={word} class="px-wall-word" data-unlit=""><Wordmark tubes label /></div>
    </div>
  );
}

export function Site({ tube }: { tube: string }) {
  const root = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const lenis = useRef<Lenis | null>(null);
  const tint = { color: tube };

  useLayoutEffect(() => {
    const el = root.current!, sc = scroller.current!;
    el.querySelectorAll(".px-nav [data-tube]").forEach((t, i) => strike(t, `nav${i}`, 150 + i * 90, 1, tint));
    const drv = driver(el, sc, (v) => hurry(tempoFor(v)));
    const hs = heavyScroll(sc, content.current!);
    lenis.current = hs.lenis;

    // The hero copy stays dark until the mark locks.
    const top = el.querySelector<HTMLElement>(".px-hero")!;
    let lit = false;
    const h = hero(stage.current!, {
      tube, mode: "intro", hold: 14000,
      layout: (w, ht) => {
        const free = ht - 128;
        return w < 820
          ? { cx: w * 0.46, cy: 72 + free * 0.29, size: Math.min(w * 0.6, free * 0.36), top: 72, bottom: 56 }
          : { cx: w * 0.71, cy: 72 + free * 0.47, size: Math.min(free * 0.6, w * 0.33), top: 72, bottom: 56 };
      },
      pointer: () => drv.pointer,
      scroll: drv.scroll,
      onLock: () => {
        if (lit) return;
        lit = true;
        top.removeAttribute("data-unlit");
        strikeAll(top, "hero", 1, 90, tint);
        setTimeout(() => tear(top.querySelector<HTMLElement>("h1"), "h1"), 60);
      },
    });
    const onScroll = () => { if (sc.scrollTop > 30) h.skip(); };
    sc.addEventListener("scroll", onScroll, { passive: true });

    // Sections stay dark until they first scroll into view. Fast scrollers get shorter strikes.
    const secs = [...el.querySelectorAll<HTMLElement>(".px-section")];
    secs.forEach((s) => s.setAttribute("data-unlit", ""));
    const io = new IntersectionObserver((es) => {
      for (const e of es) {
        if (!e.isIntersecting) continue;
        const s = e.target as HTMLElement, tempo = tempoFor(drv.speed());
        s.removeAttribute("data-unlit");
        strikeAll(s, s.id, tempo, 60, tint);
        if (tempo > 0.5) setTimeout(() => tear(s.querySelector<HTMLElement>("h2"), s.id), 650);
        io.unobserve(s);
      }
    }, { root: sc, threshold: 0.12 });
    secs.forEach((s) => io.observe(s));
    const stopIdle = idleTwitches(el, "h1 [data-tube], h2[data-tube], .px-nav [data-tube], .px-plat-name, .px-foot-word [data-tube]");
    document.fonts?.ready.then(drv.measure);
    return () => { io.disconnect(); sc.removeEventListener("scroll", onScroll); h.stop(); hs.stop(); drv.stop(); stopIdle(); };
  }, []);

  const go = (id: string) => {
    const t = root.current!.querySelector<HTMLElement>(`#${id}`);
    if (t && lenis.current) lenis.current.scrollTo(t, { duration: 1.4, offset: id === "top" ? 0 : -40 });
    else t?.scrollIntoView();
  };
  const jump = (id: string) => (e: Event) => { e.preventDefault(); go(id); };

  return (
    <div ref={root} class="px" style={{ "--tube": tube }}>
      <div ref={scroller} class="px-scroller">
        <div ref={content}>
          <section class="px-hero" id="top" data-unlit="">
            <div ref={stage} class="px-stage" />
            <div class="px-hero-copy">
              <h1 class="px-display">
                <span data-tube="">One GPUI app.</span>
                <span data-tube="" class="px-outline">Every platform.</span>
              </h1>
              <p class="px-lede" data-tube="">Write it once in Rust. Ship it to desktop, iOS, Android, touchscreen laptops and the web.</p>
              <div class="px-row">
                <a class="px-btn px-solid" data-tube="" href="#code" onClick={jump("code")}>Get started &rarr;</a>
                <a class="px-btn" data-tube="" href={GH}>Star on GitHub</a>
              </div>
            </div>
            <div class="px-ticker" data-tube="" aria-hidden="true">
              <div>{[0, 1].map(() => TICKER.map((t) => <span>{t}<i /></span>))}</div>
            </div>
          </section>

          <section class="px-section" id="platforms">
            <h2 class="px-display px-echo" data-tube="">Every platform</h2>
            <p class="px-lede" data-tube="">Five places to run the same app. Parallax only builds what upstream GPUI doesn't already have.</p>
            <ul class="px-plats">
              {PLATFORMS.map((p, i) => (
                <li class="px-plat" onPointerEnter={(e) => { blink((e.currentTarget as HTMLElement).firstElementChild!); document.getElementById("plat-island")?.setAttribute("data-look", p.look); }} onClick={() => document.getElementById("plat-island")?.setAttribute("data-look", p.look)}>
                  <span class="px-plat-name px-display" data-tube="" data-z={i % 2 ? -0.6 : 0.6}>{p.name}</span>
                  <span class="px-plat-logos" data-tube="">{p.logos.map((id) => <Logo id={id} />)}</span>
                  <span class="px-plat-text" data-tube=""><b>{p.sub}</b>{p.text}</span>
                </li>
              ))}
            </ul>
            <div class="px-devs px-island" data-tube="">
              <div class="px-dev d1">
                <i /><i />
                <div class="px-dev-main"><parallax-island id="plat-island" demo="settings_card" data-look="liquid27" data-appearance="dark" style="display:block;width:100%;height:100%"><span>Live card</span></parallax-island></div>
              </div>
              <p class="px-label">Point at a platform: this card is real Parallax, re-skinned in that platform's look.</p>
            </div>
          </section>

          <Viewpoints />
          <Code />

          <Features />

          <section class="px-section px-start" id="start">
            <h2 class="px-display px-echo" data-tube="">Ship it<br />everywhere</h2>
            <p class="px-lede" data-tube="">Parallax is open source under Apache 2.0. It adds to GPUI as crates and keeps upstream's renderers.</p>
            <pre class="px-pre px-install" data-tube=""><code>{"cargo install cargo-parallax\ncargo parallax run android"}</code></pre>
            <div class="px-row">
              <a class="px-btn px-solid" data-tube="" href={GH}>Star on GitHub</a>
              <a class="px-btn" data-tube="" href="docs/">Read the docs</a>
              <a class="px-btn" data-tube="" href="#top" onClick={jump("top")}>Back to top</a>
            </div>
          </section>

          <footer class="px-section px-foot" id="foot">
            <div class="px-foot-word" data-tube="">
              <Wordmark class="g2" /><Wordmark class="g1" /><Wordmark tubes label />
            </div>
            <div class="px-foot-row" data-tube="">
              <span>Apache 2.0</span>
              <a href={GH}>github.com/xuckless/parallax</a>
            </div>
            <p class="px-fine" data-tube="">
              Apple, the Apple logo, iPhone, iPad and macOS are trademarks of Apple Inc. Android is a trademark of Google LLC. Windows is a trademark of the Microsoft group of companies. Linux is the registered trademark of Linus Torvalds, and Tux was drawn by Larry Ewing. WebAssembly, GPUI and all other names and logos belong to their owners. They appear here only to name the platforms Parallax targets. Parallax is an independent open-source project, not affiliated with, sponsored by or endorsed by any of them.
            </p>
          </footer>
        </div>
      </div>

      <header class="px-nav">
        <a class="px-brand" data-tube="" href="#top" aria-label="Parallax home" onClick={jump("top")}><Mark size={30} /><Wordmark height={17} /></a>
        <nav aria-label="Main">
          {NAV.map((n) => <a data-tube="" href={`#${n.value}`} onClick={jump(n.value)}>{n.label}</a>)}
          <a data-tube="" href="docs/">Docs</a>
          <a data-tube="" href={GH}>GitHub</a>
        </nav>
        <div class="px-nav-menu" data-tube=""><Dropdown label="Menu" options={NAV} onChange={go} align="right" /></div>
      </header>
    </div>
  );
}

function Viewpoints() {
  const [hot, setHot] = useState(0);
  const planes = useRef<HTMLDivElement>(null);
  const pick = (i: number) => {
    if (i === hot) return;
    setHot(i);
    const p = planes.current?.children[i];
    if (p) blink(p);
  };
  return (
    <section class="px-section" id="viewpoints">
      <h2 class="px-display px-echo" data-tube="">One scene,<br />many viewpoints</h2>
      <p class="px-lede" data-tube="">That's the name. Your app is the scene, and each platform is another place to stand and look at it.</p>
      <div class="px-view">
        <ol class="px-layers">
          {LAYERS.map((l, i) => (
            <li class={i === hot ? "hot" : ""} data-tube="" tabIndex={0} onPointerEnter={() => pick(i)} onFocus={() => pick(i)}>
              <h3>{l.name}</h3>
              <p>{l.text}</p>
            </li>
          ))}
        </ol>
        <div class="px-stack" data-tube="" data-z="1" aria-hidden="true">
          <div ref={planes} class="px-rig">
            {LAYERS.map((l, i) => (
              <div class={`px-plane${i === hot ? " hot" : ""}`} style={{ "--i": i }}><b>{l.name}</b><small>Z-{String(i * 160).padStart(2, "0")}</small></div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}

function Code() {
  const [dev, setDev] = useState(1);
  const [auto, setAuto] = useState(true);
  const runs = useRef<HTMLParagraphElement>(null);
  const show = (i: number) => {
    if (i === dev) return;
    afterimage(runs.current);
    setDev(i);
  };
  useEffect(() => (auto ? every(3400, () => show((dev + 1) % DEVICES.length)) : undefined), [auto, dev]);
  useEffect(() => { if (runs.current) blink(runs.current); }, [dev]);
  return (
    <section class="px-section" id="code">
      <h2 class="px-display px-echo" data-tube="">Write it once</h2>
      <p class="px-lede" data-tube="">This is plain GPUI. Nothing in the view names a platform.</p>
      <div class="px-code">
        <pre class="px-pre" data-tube="" tabIndex={0}><code>{CODE}</code></pre>
        <div class="px-devs" data-tube="">
          <Tabs items={DEVICES.map((d) => d.tab)} value={dev} onChange={(i) => { setAuto(false); show(i); }} />
          <div class={`px-dev d${dev}`}>
            <i /><i />
            <div class="px-dev-main"><parallax-island demo="hello" data-look="neutral" data-appearance="dark" style="display:block;width:100%;height:100%"><span>Hello, World!</span></parallax-island></div>
          </div>
          <p ref={runs} class="px-label">{DEVICES[dev].runs}</p>
        </div>
      </div>
    </section>
  );
}

function Features() {
  const [tab, setTab] = useState(0);
  const f = FEATURES[tab];
  return (
    <section class="px-section" id="features">
      <h2 class="px-display px-echo" data-tube="">What's in<br />the box</h2>
      <p class="px-lede" data-tube="">The 0.6 line brings five looks over one set of widgets, glass, motion and HDR. Try three of them live.</p>
      <div class="px-code">
        <div class="px-devs" data-tube="">
          <Tabs items={FEATURES.map((x) => x.tab)} value={tab} onChange={setTab} />
          <div class="px-dev d1">
            <i /><i />
            <div class="px-dev-main"><parallax-island key={f.demo} demo={f.demo} data-look={f.look} data-appearance="dark" style="display:block;width:100%;height:100%"><span>{f.tab}</span></parallax-island></div>
          </div>
          <p class="px-label">{f.note}</p>
        </div>
        <ol class="px-layers">
          {BOX.map((b) => (
            <li data-tube="">
              <h3>{b.name}</h3>
              <p>{b.text}</p>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
