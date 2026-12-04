import { defineConfig } from "vite";
import { resolve } from "node:path";

// The homepage: the owner's design, built as is. `docs/islands.js` is served by the docs site (scripts/docs-site.sh
// copies dist/ into the site root), so the build leaves it external.
export default defineConfig({
  base: "./",
  resolve: { alias: { "@utils": resolve(import.meta.dirname, "utils") } },
  build: { outDir: "dist", emptyOutDir: true },
  esbuild: { jsx: "automatic", jsxImportSource: "preact" },
});
