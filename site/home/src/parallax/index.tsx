import { render } from "preact";
import type { Mount } from "@utils/types";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./parallax.css";
import { Site, Wall } from "./site";

/** Options: wallpaper=1 (the hero loop only), preview=1 (the same, faster, for the gallery), tube=RRGGBB. */
export const mount: Mount = (target, options = {}) => {
  const root = document.createElement("div");
  root.style.cssText = "position:relative;width:100%;height:100%";
  target.append(root);
  const tube = /^[0-9a-f]{6}$/i.test(options.tube ?? "") ? `#${options.tube}` : "#FF4A1C";
  const wall = options.wallpaper === "1" || options.preview === "1";
  render(wall ? <Wall tube={tube} preview={options.preview === "1"} /> : <Site tube={tube} />, root);
  return {
    dispose() {
      render(null, root);
      root.remove();
    },
  };
};
