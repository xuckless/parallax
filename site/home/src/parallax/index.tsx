import { hydrate, render } from "preact";
import type { Mount } from "@utils/types";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./parallax.css";
import { Site, Wall } from "./site";

/** The root element's style. prerender.tsx writes the same root, so the client can hydrate it. */
export const ROOT_STYLE = "position:relative;width:100%;height:100%";
export const TUBE = "#FF4A1C";

/** Options: wallpaper=1 (the hero loop only), preview=1 (the same, faster, for the gallery), tube=RRGGBB. */
export const mount: Mount = (target, options = {}) => {
  const tube = /^[0-9a-f]{6}$/i.test(options.tube ?? "") ? `#${options.tube}` : TUBE;
  const wall = options.wallpaper === "1" || options.preview === "1";
  // The built homepage carries the site prerendered (prerender.tsx), so crawlers and agents read it without script.
  // Hydrate it when the page asks for exactly that; anything else renders fresh over it.
  const pre = target.querySelector<HTMLDivElement>(":scope > [data-px-root]");
  const root = pre ?? document.createElement("div");
  if (!pre) {
    root.style.cssText = ROOT_STYLE;
    target.append(root);
  }
  const app = wall ? <Wall tube={tube} preview={options.preview === "1"} /> : <Site tube={tube} />;
  if (pre && !wall && tube === TUBE) hydrate(app, root);
  else {
    root.replaceChildren();
    render(app, root);
  }
  return {
    dispose() {
      render(null, root);
      root.remove();
    },
  };
};
