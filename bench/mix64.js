const M = (1n << 64n) - 1n;
class Rng {
  constructor(s) { this.s = s; }
  next() {
    let x = this.s;
    x ^= (x << 13n) & M;
    x ^= x >> 7n;
    x ^= (x << 17n) & M;
    this.s = x;
    return x;
  }
}
function fnv(b) {
  let h = 0xcbf29ce484222325n;
  for (const x of b) h = ((h ^ BigInt(x)) * 0x100000001b3n) & M;
  return h;
}
const r = new Rng(0x2545f4914f6cdd1dn);
let t = 0n;
for (let i = 0; i < 3000000; i++) t = (t + r.next()) & M;
const buf = Uint8Array.from({ length: 1000 }, (_, i) => (i * 7) % 251);
for (let i = 0; i < 3000; i++) { t ^= fnv(buf); t = ((t << 1n) | (t >> 63n)) & M; }
console.log(t.toString(16));
