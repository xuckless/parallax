// Build step (package.json `build`): writes the homepage's markup into dist/index.html, so a request without script
// (curl, crawlers, AI agents) gets every word. index.tsx hydrates it in the browser.
import { readFileSync, writeFileSync } from "node:fs";
import { renderToString } from "preact-render-to-string";
import { ROOT_STYLE, TUBE } from "./index";
import { Site } from "./site";

const file = new URL("../dist/index.html", import.meta.url);
const page = readFileSync(file, "utf8");
const body = `<body>\n<div data-px-root style="${ROOT_STYLE}">${renderToString(<Site tube={TUBE} />)}</div>\n`;
if (!page.includes("<body>\n")) throw new Error("dist/index.html has no <body> to fill");
writeFileSync(file, page.replace("<body>\n", body));
