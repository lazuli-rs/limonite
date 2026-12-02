// node bench.mjs: computePosition with offset, flip, shift and hide, on Floating UI's source and on the port's JS
import * as ref from "./ref-core.mjs";
import * as port from "./port-fui/target/js/port_fui.js";
const platform = {
  getElementRects: ({ reference }) => ({ reference: { x: reference.x, y: reference.y, width: 100, height: 40 }, floating: { x: 0, y: 0, width: 160, height: 220 } }),
  getClippingRect: () => ({ x: 0, y: 0, width: 1024, height: 768 }),
  getDimensions: () => ({ width: 160, height: 220 }),
};
const run = (lib, i) => lib.computePosition({ x: (i * 37) % 1000, y: (i * 53) % 760 }, {}, {
  platform, placement: ["bottom", "top-start", "right-end", "left"][i % 4],
  middleware: [lib.offset(8), lib.flip(), lib.shift({ padding: 5 }), lib.hide()],
});
// the same answers first
for (let i = 0; i < 200; i++) {
  const [a, b] = [await run(ref, i), await run(port, i)];
  if (JSON.stringify(a) !== JSON.stringify(b)) { console.log("differ at", i, JSON.stringify(a), JSON.stringify(b)); process.exit(1); }
}
console.log("200 positions agree, e.g.", JSON.stringify(await run(port, 3)));
for (const [name, lib] of [["Floating UI", ref], ["port", port], ["Floating UI", ref], ["port", port]]) {
  const n = 20000, t = performance.now();
  for (let i = 0; i < n; i++) await run(lib, i);
  console.log(name.padEnd(12), ((performance.now() - t) * 1000 / n).toFixed(2), "µs per computePosition");
}
