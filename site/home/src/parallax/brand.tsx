/** Geometry from the Parallax Brand canvas. Everything is built from one sheared bar. */

export const VALUES = ["#FFFFFF", "#D4D4D4", "#8A8A8A", "#3D3D3D", "#141414"];

/** The mark in a 120×120 box, near bar first. Corners run bottom-left, bottom-right, top-right, top-left. */
export const BARS: { pts: [number, number][]; value: number }[] = [
  { pts: [[8, 112], [30, 112], [46, 32], [24, 32]], value: 0 },
  { pts: [[40, 100], [62, 100], [78, 20], [56, 20]], value: 2 },
  { pts: [[72, 88], [94, 88], [110, 8], [88, 8]], value: 3 },
];

/** The constructed wordmark, 688×100, one group of polygons per letter. */
const WORD = [
  ["0,100 20,100 40,0 20,0", "16,20 88,20 92,0 20,0", "60.4,58 80.4,58 92,0 72,0", "8.4,58 80.4,58 84.4,38 12.4,38"],
  ["88,100 108,100 128,0 108,0", "140,100 160,100 180,0 160,0", "104,20 176,20 180,0 108,0", "94.4,68 166.4,68 170.4,48 98.4,48"],
  ["176,100 196,100 216,0 196,0", "192,20 264,20 268,0 196,0", "236.4,58 256.4,58 268,0 248,0", "184.4,58 256.4,58 260.4,38 188.4,38", "218.4,58 238.4,58 248,100 228,100"],
  ["264,100 284,100 304,0 284,0", "316,100 336,100 356,0 336,0", "280,20 352,20 356,0 284,0", "270.4,68 342.4,68 346.4,48 274.4,48"],
  ["352,100 372,100 392,0 372,0", "352,100 414,100 418,80 356,80"],
  ["430,100 450,100 470,0 450,0", "430,100 492,100 496,80 434,80"],
  ["508,100 528,100 548,0 528,0", "560,100 580,100 600,0 580,0", "524,20 596,20 600,0 528,0", "514.4,68 586.4,68 590.4,48 518.4,48"],
  ["616,0 638,0 668,100 646,100", "666,0 688,0 618,100 596,100"],
];

export function Mark({ size = 30 }: { size?: number }) {
  return (
    <svg viewBox="0 0 120 120" width={size} height={size} aria-hidden="true" style={{ display: "block", flex: "none" }}>
      {[...BARS].reverse().map((b) => <polygon points={b.pts.join(" ")} fill={VALUES[b.value]} />)}
    </svg>
  );
}

/** `tubes` makes every letter its own tube, so the word can strike letter by letter. */
export function Wordmark({ height = 17, tubes, class: cls, label }: { height?: number; tubes?: boolean; class?: string; label?: boolean }) {
  return (
    <svg class={cls} viewBox="0 0 688 100" height={height} role={label ? "img" : undefined} aria-label={label ? "Parallax" : undefined} aria-hidden={label ? undefined : "true"}
      style={{ display: "block", overflow: "visible", aspectRatio: "688 / 100" }} fill="currentColor">
      {WORD.map((letter) => <g data-tube={tubes ? "" : undefined}>{letter.map((p) => <polygon points={p} />)}</g>)}
    </svg>
  );
}
