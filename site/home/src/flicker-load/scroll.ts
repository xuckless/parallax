import Lenis from "lenis";
import "lenis/dist/lenis.css";

/**
 * Heavy smooth scroll on the idea's own scroller (never window/body): wheel input
 * moves a target and the page catches up with weight. Touch stays native.
 */
export function heavyScroll(wrapper: HTMLElement, content: HTMLElement) {
  const lenis = new Lenis({ wrapper, content, eventsTarget: wrapper, lerp: 0.07, wheelMultiplier: 0.8, smoothWheel: true });
  let raf = 0;
  const tick = (t: number) => {
    lenis.raf(t);
    raf = requestAnimationFrame(tick);
  };
  raf = requestAnimationFrame(tick);
  return { lenis, stop: () => { cancelAnimationFrame(raf); lenis.destroy(); } };
}
