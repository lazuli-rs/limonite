// the hand-lowered functions (hybrid) against Floating UI's own, over placements, flip's options and cramped viewports
import * as ref from "./ref-core-plain.mjs";
import * as hyb from "./hybrid-core.mjs";
const placements = ["top", "bottom", "left", "right", "top-start", "top-end", "bottom-start", "bottom-end", "left-start", "left-end", "right-start", "right-end"];
const flipOpts = [undefined, {}, { crossAxis: "alignment" }, { fallbackAxisSideDirection: "start" }, { fallbackAxisSideDirection: "end", crossAxis: false },
  { fallbackStrategy: "initialPlacement" }, { flipAlignment: false }, { fallbackPlacements: ["left", "top-end"] }, { mainAxis: false, padding: { top: 30 } }, (s) => ({ padding: s.x % 7 })];
const platform = (vw, vh, rtl) => ({
  getElementRects: ({ reference }) => ({ reference: { x: reference.x, y: reference.y, width: reference.w, height: 30 }, floating: { x: 0, y: 0, width: 140, height: 180 } }),
  getClippingRect: () => ({ x: 0, y: 0, width: vw, height: vh }),
  getDimensions: () => ({ width: 140, height: 180 }),
  ...(rtl ? { isRTL: async () => true } : {}),
});
let n = 0, bad = 0;
for (let i = 0; i < 4000; i++) {
  const vw = [300, 500, 1024][i % 3], vh = [220, 400, 768][(i >> 2) % 3];
  const run = (lib) => lib.computePosition({ x: (i * 37) % vw, y: (i * 53) % vh, w: 20 + (i % 5) * 40 }, {}, {
    platform: platform(vw, vh, i % 11 === 0), placement: placements[i % placements.length],
    middleware: [lib.offset(i % 3 * 6), lib.flip(flipOpts[i % flipOpts.length]), lib.shift({ padding: 5 }), i % 2 ? lib.hide() : null, lib.size({ apply() {} })],
  }).then((r) => JSON.stringify(r), (e) => "threw " + e.message);
  const [a, b] = [await run(ref), await run(hyb)];
  n++; if (a !== b) { if (bad++ < 3) console.log("differ at", i, "\n ", a, "\n ", b); }
}
console.log(`${n - bad} of ${n} agree`);
