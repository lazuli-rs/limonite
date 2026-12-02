// the workloads of sigbench/src/main.rs on Solid 2.0.4's own signals
import { createSignal, createMemo, createRenderEffect, createRoot, flush } from "./signals-npm/dist/prod/index.js";
const on = (read, f) => createRoot(() => createRenderEffect(read, f));
const time = (label, rounds, made, run, check) => {
  const t = performance.now();
  run();
  const ran = performance.now() - t;
  console.log(`${label} check ${check()} | create ${made.toFixed(2)} ms | ${(ran * 1000 / rounds).toFixed(1)} µs per round`);
};
{
  const n = 1000, t0 = performance.now();
  const sigs = Array.from({ length: n }, (_, i) => createSignal(i));
  const memos = sigs.map(([s]) => createMemo(() => s() * 2));
  const sum = createMemo(() => { let t = 0; for (const m of memos) t += m(); return t; });
  let seen = 0;
  on(() => sum(), (v) => { seen = v; });
  flush();
  const rounds = 20000;
  time("A wide   ", rounds, performance.now() - t0, () => { for (let r = 0; r < rounds; r++) { sigs[(r * 7) % n][1](r); flush(); } }, () => seen);
}
{
  const t0 = performance.now();
  const [s, setS] = createSignal(0);
  let last = s;
  for (let i = 0; i < 1000; i++) { const p = last; last = createMemo(() => p() + 1); }
  let seen = 0;
  const end = last;
  on(() => end(), (v) => { seen = v; });
  flush();
  const rounds = 2000;
  time("B deep   ", rounds, performance.now() - t0, () => { for (let r = 0; r < rounds; r++) { setS(r); flush(); } }, () => seen);
}
{
  const n = 1000, t0 = performance.now();
  const sigs = Array.from({ length: n }, (_, i) => createSignal(i));
  let total = 0;
  for (const [s] of sigs) on(() => s(), (v) => { total += v; });
  flush();
  const rounds = 200;
  time("C effects", rounds, performance.now() - t0, () => { for (let r = 0; r < rounds; r++) { sigs.forEach(([, set], i) => set(r * n + i)); flush(); } }, () => total);
}
