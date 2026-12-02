import * as ref from "./ref-core-plain.mjs";
import * as hyb from "./hybrid-core.mjs";
const platform = { getElementRects: ({ reference }) => ({ reference: { x: reference.x, y: reference.y, width: 100, height: 40 }, floating: { x: 0, y: 0, width: 160, height: 220 } }), getClippingRect: () => ({ x: 0, y: 0, width: 1024, height: 768 }), getDimensions: () => ({ width: 160, height: 220 }) };
const run = (lib, i) => lib.computePosition({ x: (i * 37) % 1000, y: (i * 53) % 760 }, {}, { platform, placement: ["bottom", "top-start", "right-end", "left"][i % 4], middleware: [lib.offset(8), lib.flip(), lib.shift({ padding: 5 }), lib.hide()] });
for (const [name, lib] of [["Floating UI", ref], ["hand-lowered", hyb], ["Floating UI", ref], ["hand-lowered", hyb]]) {
  const n = 40000, t = performance.now();
  for (let i = 0; i < n; i++) await run(lib, i);
  console.log(name.padEnd(13), ((performance.now() - t) * 1000 / n).toFixed(2), "µs per computePosition");
}
