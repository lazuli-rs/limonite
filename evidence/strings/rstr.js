// UTF-8 string object. js: full text as a native JS string (or null). b: UTF-8 bytes, valid for the first bn bytes
// (or null); pend: text appended since b was last valid. n: UTF-8 length. ascii: every char < 0x80.
const hasTD = typeof TextDecoder !== 'undefined';
const enc = hasTD ? new TextEncoder() : null, dec = hasTD ? new TextDecoder('utf-8', { ignoreBOM: true }) : null;
const NA = /[^\x00-\x7f]/;
function u8len(s) { let n = 0; for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); if (c < 128) n++; else if (c < 2048) n += 2; else if (c >= 0xd800 && c < 0xdc00) { i++; n += 4 } else n += 3 } return n }
function putU8(b, o, s) {
  if (hasTD && s.length > 64) { return o + enc.encodeInto(s, b.subarray(o)).written }
  for (let i = 0; i < s.length; i++) { let c = s.charCodeAt(i);
    if (c < 128) b[o++] = c; else if (c < 2048) { b[o++] = 192 | c >> 6; b[o++] = 128 | c & 63 }
    else if (c >= 0xd800 && c < 0xdc00) { c = 0x10000 + ((c & 1023) << 10 | s.charCodeAt(++i) & 1023); b[o++] = 240 | c >> 18; b[o++] = 128 | c >> 12 & 63; b[o++] = 128 | c >> 6 & 63; b[o++] = 128 | c & 63 }
    else { b[o++] = 224 | c >> 12; b[o++] = 128 | c >> 6 & 63; b[o++] = 128 | c & 63 } }
  return o }
function getU8(b, o, e) {
  if (hasTD && e - o > 64) return dec.decode(b.subarray(o, e));
  let s = ''; while (o < e) { const c = b[o++];
    if (c < 128) s += String.fromCharCode(c); else if (c < 224) s += String.fromCharCode((c & 31) << 6 | b[o++] & 63);
    else if (c < 240) { s += String.fromCharCode((c & 15) << 12 | (b[o] & 63) << 6 | b[o + 1] & 63); o += 2 }
    else { s += String.fromCodePoint((c & 7) << 18 | (b[o] & 63) << 12 | (b[o + 1] & 63) << 6 | b[o + 2] & 63); o += 3 } }
  return s }
class RStr {
  constructor(js, n, ascii) { this.js = js; this.b = null; this.bn = 0; this.pend = ''; this.n = n; this.ascii = ascii; this.chars = 0 }
  static lit(s) { const a = !NA.test(s); return new RStr(s, a ? s.length : u8len(s), a) }
  toJs() { return this.js !== null ? this.js : (this.js = getU8(this.b, 0, this.n)) }
  toString() { return this.toJs() }              // DOM setters call this
  grow(n) { if (this.b === null || this.b.length < n) { const c = new Uint8Array(Math.max(n, this.b === null ? 16 : this.b.length * 2)); if (this.b !== null) c.set(this.b.subarray(0, this.bn)); this.b = c } }
  bytes() { if (this.b === null) { this.grow(this.n); this.bn = putU8(this.b, 0, this.js) } else if (this.bn < this.n) { this.grow(this.n); this.bn = putU8(this.b, this.bn, this.pend); this.pend = '' } return this.b }
  pushText(s, n, ascii) {
    if (this.js === null) { this.bytes(); this.grow(this.n + n); this.bn = putU8(this.b, this.bn, s) }
    else { this.js += s; if (this.b !== null) this.pend += s }
    this.n += n; this.ascii = this.ascii && ascii }
  pushStr(x) {                                   // x: { r, o, n }
    const r = x.r;
    if (x.n === r.n) this.pushText(r.toJs(), r.n, r.ascii);
    else if (r.ascii) this.pushText(r.js !== null ? r.js.substring(x.o, x.o + x.n) : getU8(r.b, x.o, x.o + x.n), x.n, true);
    else { const s = getU8(r.bytes(), x.o, x.o + x.n); this.pushText(s, x.n, !NA.test(s)) } }
  push(c) {                                      // char; a run of pushes switches to bytes
    if (this.js !== null && ++this.chars > 32) { this.bytes(); this.js = null }
    if (this.js === null) { this.bytes(); if (c < 128) { if (this.b.length === this.n) this.grow(this.n + 1); this.b[this.n++] = c; this.bn = this.n } else { const s = String.fromCodePoint(c); this.grow(this.n + 4); this.bn = this.n = putU8(this.b, this.n, s); this.ascii = false } }
    else if (c < 128) this.pushText(String.fromCharCode(c), 1, true); else this.pushText(String.fromCodePoint(c), c < 2048 ? 2 : c < 65536 ? 3 : 4, false) }
  bytesMut() { this.bytes(); this.js = null; this.ascii = false; return this.b } // in-place edits
  truncate(n) { if (this.ascii && this.js !== null && this.b === null) this.js = this.js.substring(0, n); else { this.bytes(); if (this.js !== null) this.js = this.ascii ? this.js.substring(0, n) : null; this.bn = n } this.n = n }
  byteAt(i) { return this.ascii && this.js !== null ? this.js.charCodeAt(i) : this.bytes()[i] }
  eq(o) { if (this.n !== o.n) return false; if (this.js !== null || o.js !== null) return this.toJs() === o.toJs(); const a = this.bytes(), b = o.bytes(); for (let i = 0; i < this.n; i++) if (a[i] !== b[i]) return false; return true }
}
