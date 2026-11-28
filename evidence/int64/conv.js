// node conv.js <case>   or   jsc conv.js -- <case>
const A = typeof process !== "undefined" ? process.argv.slice(2) : arguments; const now = typeof performance !== "undefined" ? () => performance.now() : () => preciseTime() * 1000;
const U = new Uint32Array(2), B = new BigUint64Array(U.buffer);
let lo = 0x12345678, hi = 0x9abcdef0, big = 0x9abcdef012345678n, sink = 0, bs = 0n;
const obj = { v: big }; const N = 2e6;
const M = 0xffffffffffffffffn, as = (x) => BigInt.asUintN(64, x);
const cases = {
  "big->pair  Number(x>>32n)": () => { let x = obj.v; for (let i = 0; i < N; i++) { sink += Number(BigInt.asUintN(32, x)) + Number(x >> 32n); x = obj.v; } },
  "big->pair  shared buffer": () => { for (let i = 0; i < N; i++) { B[0] = obj.v; sink += U[0] + U[1]; } },
  "pair->big  shift+or": () => { for (let i = 0; i < N; i++) { obj.v = (BigInt(hi) << 32n) | BigInt((lo + i) >>> 0); } },
  "pair->big  shared buffer": () => { for (let i = 0; i < N; i++) { U[0] = lo + i; U[1] = hi; obj.v = B[0]; } },
  "round trip shared buffer": () => { for (let i = 0; i < N; i++) { B[0] = obj.v; let l = U[0], h = U[1]; l = (l ^ h) >>> 0; U[0] = l; U[1] = h; obj.v = B[0]; } },
  "xorshift64 BigInt, field": () => { for (let i = 0; i < N; i++) { let x = obj.v; x ^= as(x << 13n); x ^= x >> 7n; x ^= as(x << 17n); obj.v = x; } },
  "xorshift64 BigInt, local": () => { let x = obj.v; for (let i = 0; i < N; i++) { x ^= as(x << 13n); x ^= x >> 7n; x ^= as(x << 17n); } obj.v = x; },
  "xorshift64 pairs, field": () => { for (let i = 0; i < N; i++) { B[0] = obj.v; let l = U[0] | 0, h = U[1] | 0, a, b; a = l << 13; b = (h << 13) | (l >>> 19); l ^= a; h ^= b; a = (l >>> 7) | (h << 25); b = h >>> 7; l ^= a; h ^= b; a = l << 17; b = (h << 17) | (l >>> 15); l ^= a; h ^= b; U[0] = l; U[1] = h; obj.v = B[0]; } },
  "xorshift64 pairs, local": () => { B[0] = obj.v; let l = U[0] | 0, h = U[1] | 0; for (let i = 0; i < N; i++) { let a, b; a = l << 13; b = (h << 13) | (l >>> 19); l ^= a; h ^= b; a = (l >>> 7) | (h << 25); b = h >>> 7; l ^= a; h ^= b; a = l << 17; b = (h << 17) | (l >>> 15); l ^= a; h ^= b; } U[0] = l; U[1] = h; obj.v = B[0]; },
  "fnv1a mul BigInt, local": () => { let x = obj.v; for (let i = 0; i < N; i++) { x = as((x ^ BigInt(i & 255)) * 0x100000001b3n); } obj.v = x; },
  "fnv1a mul pairs, local": () => { B[0] = obj.v; let l = U[0], h = U[1]; for (let i = 0; i < N; i++) { l = (l ^ (i & 255)) >>> 0; const p = l * 0x1b3, l2 = p >>> 0; h = (Math.imul(h, 0x1b3) + Math.floor(p / 4294967296) + Math.imul(l, 256)) >>> 0; l = l2; } U[0] = l; U[1] = h; obj.v = B[0]; },
  "add BigInt, local": () => { let x = obj.v; for (let i = 0; i < N; i++) x = as(x + 12345n); obj.v = x; },
  "add pairs, local": () => { B[0] = obj.v; let l = U[0], h = U[1]; for (let i = 0; i < N; i++) { const s = l + 12345; l = s >>> 0; h = (h + (s > 4294967295 ? 1 : 0)) >>> 0; } U[0] = l; U[1] = h; obj.v = B[0]; },
  "compare+div BigInt": () => { let x = obj.v, n = 0; for (let i = 0; i < N; i++) { if (x % 2n === 0n) n++; x = as(x / 2n + 5n); if (x < 3n) x = 999999999999n; } sink += n; },
};
const f = cases[A[0]]; if (!f) { (typeof print !== "undefined" && typeof process === "undefined" ? print : console.log)(Object.keys(cases).join("\n")); } else { f(); f(); let best = 1e9; for (let k = 0; k < 5; k++) { const t = now(); f(); best = Math.min(best, now() - t); } (typeof process === "undefined" ? print : console.log)((best / N * 1e6).toFixed(1)); }
