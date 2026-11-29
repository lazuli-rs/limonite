// T16 (docs/TORTURE.md): SipHash-2-4, xorshift128+, splitmix64, FNV-1a and CRC-64 (XZ, ECMA-182) against known vectors, with the state in locals, struct fields, arrays, Vec, Cell and Box
#![allow(deprecated)]
use std::cell::Cell;
use std::hash::{Hasher, SipHasher};
use std::hint::black_box as bb;

// SipHash-2-4, key 00 01 .. 0f, message 00 01 .. (n-1), n = 0..63: the reference implementation's vectors_sip64
const SIP_VECTORS: [u64; 64] = [
    0x726fdb47dd0e0e31, 0x74f839c593dc67fd, 0x0d6c8009d9a94f5a, 0x85676696d7fb7e2d,
    0xcf2794e0277187b7, 0x18765564cd99a68d, 0xcbc9466e58fee3ce, 0xab0200f58b01d137,
    0x93f5f5799a932462, 0x9e0082df0ba9e4b0, 0x7a5dbbc594ddb9f3, 0xf4b32f46226bada7,
    0x751e8fbc860ee5fb, 0x14ea5627c0843d90, 0xf723ca908e7af2ee, 0xa129ca6149be45e5,
    0x3f2acc7f57c29bdb, 0x699ae9f52cbe4794, 0x4bc1b3f0968dd39c, 0xbb6dc91da77961bd,
    0xbed65cf21aa2ee98, 0xd0f2cbb02e3b67c7, 0x93536795e3a33e88, 0xa80c038ccd5ccec8,
    0xb8ad50c6f649af94, 0xbce192de8a85b8ea, 0x17d835b85bbb15f3, 0x2f2e6163076bcfad,
    0xde4daaaca71dc9a5, 0xa6a2506687956571, 0xad87a3535c49ef28, 0x32d892fad841c342,
    0x7127512f72f27cce, 0xa7f32346f95978e3, 0x12e0b01abb051238, 0x15e034d40fa197ae,
    0x314dffbe0815a3b4, 0x027990f029623981, 0xcadcd4e59ef40c4d, 0x9abfd8766a33735c,
    0x0e3ea96b5304a7d0, 0xad0c42d6fc585992, 0x187306c89bc215a9, 0xd4a60abcf3792b95,
    0xf935451de4f21df2, 0xa9538f0419755787, 0xdb9acddff56ca510, 0xd06c98cd5c0975eb,
    0xe612a3cb9ecba951, 0xc766e62cfcadaf96, 0xee64435a9752fe72, 0xa192d576b245165a,
    0x0a8787bf8ecb74b2, 0x81b3e73d20b49b6f, 0x7fa8220ba3b2ecea, 0x245731c13ca42499,
    0xb78dbfaf3a8d83bd, 0xea1ad565322a1a0b, 0x60e61c23a3795013, 0x6606d7e446282b93,
    0x6ca4ecb15c5f91e1, 0x9f626da15c9625f3, 0xe51b38608ef25f57, 0x958a324ceb064572,
];

fn key() -> (u64, u64) {
    let k: [u8; 16] = std::array::from_fn(|i| i as u8);
    (u64::from_le_bytes(k[..8].try_into().unwrap()), u64::from_le_bytes(k[8..].try_into().unwrap()))
}

fn word(m: &[u8], i: usize) -> u64 { u64::from_le_bytes(m[i..i + 8].try_into().unwrap()) }

fn last_word(m: &[u8]) -> u64 {
    let tail = &m[m.len() / 8 * 8..];
    let mut b = (m.len() as u64) << 56;
    for (i, &x) in tail.iter().enumerate() { b |= (x as u64) << (8 * i); }
    b
}

// 1. the state in locals
#[inline(never)]
fn sip_locals(k0: u64, k1: u64, m: &[u8]) -> u64 {
    let mut v0 = k0 ^ 0x736f6d6570736575;
    let mut v1 = k1 ^ 0x646f72616e646f6d;
    let mut v2 = k0 ^ 0x6c7967656e657261;
    let mut v3 = k1 ^ 0x7465646279746573;
    macro_rules! round { () => {
        v0 = v0.wrapping_add(v1); v1 = v1.rotate_left(13); v1 ^= v0; v0 = v0.rotate_left(32);
        v2 = v2.wrapping_add(v3); v3 = v3.rotate_left(16); v3 ^= v2;
        v0 = v0.wrapping_add(v3); v3 = v3.rotate_left(21); v3 ^= v0;
        v2 = v2.wrapping_add(v1); v1 = v1.rotate_left(17); v1 ^= v2; v2 = v2.rotate_left(32);
    } }
    let mut i = 0;
    while i + 8 <= m.len() {
        let w = word(m, i);
        v3 ^= w; round!(); round!(); v0 ^= w;
        i += 8;
    }
    let b = last_word(m);
    v3 ^= b; round!(); round!(); v0 ^= b;
    v2 ^= 0xff;
    round!(); round!(); round!(); round!();
    v0 ^ v1 ^ v2 ^ v3
}

// 2. the state in struct fields, mutated through &mut self
struct Sip { v0: u64, v1: u64, v2: u64, v3: u64, tag: u8, len: usize }
impl Sip {
    fn new(k0: u64, k1: u64) -> Sip {
        Sip { v0: k0 ^ 0x736f6d6570736575, v1: k1 ^ 0x646f72616e646f6d, v2: k0 ^ 0x6c7967656e657261, v3: k1 ^ 0x7465646279746573, tag: 7, len: 0 }
    }
    #[inline(never)]
    fn round(&mut self) {
        self.v0 = self.v0.wrapping_add(self.v1); self.v1 = self.v1.rotate_left(13); self.v1 ^= self.v0; self.v0 = self.v0.rotate_left(32);
        self.v2 = self.v2.wrapping_add(self.v3); self.v3 = self.v3.rotate_left(16); self.v3 ^= self.v2;
        self.v0 = self.v0.wrapping_add(self.v3); self.v3 = self.v3.rotate_left(21); self.v3 ^= self.v0;
        self.v2 = self.v2.wrapping_add(self.v1); self.v1 = self.v1.rotate_left(17); self.v1 ^= self.v2; self.v2 = self.v2.rotate_left(32);
    }
    fn absorb(&mut self, w: u64) { self.v3 ^= w; self.round(); self.round(); self.v0 ^= w; self.len += 8; }
    fn hash(mut self, m: &[u8]) -> u64 {
        for c in m.chunks_exact(8) { self.absorb(u64::from_le_bytes(c.try_into().unwrap())); }
        self.absorb(last_word(m));
        self.v2 ^= 0xff;
        for _ in 0..4 { self.round(); }
        self.v0 ^ self.v1 ^ self.v2 ^ self.v3
    }
}

// 3. the state in an array, rounds through indices
#[inline(never)]
fn round_arr(v: &mut [u64; 4]) {
    v[0] = v[0].wrapping_add(v[1]); v[1] = v[1].rotate_left(13); v[1] ^= v[0]; v[0] = v[0].rotate_left(32);
    v[2] = v[2].wrapping_add(v[3]); v[3] = v[3].rotate_left(16); v[3] ^= v[2];
    v[0] = v[0].wrapping_add(v[3]); v[3] = v[3].rotate_left(21); v[3] ^= v[0];
    v[2] = v[2].wrapping_add(v[1]); v[1] = v[1].rotate_left(17); v[1] ^= v[2]; v[2] = v[2].rotate_left(32);
}
fn sip_array(k: [u64; 2], m: &[u8]) -> u64 {
    let consts = [0x736f6d6570736575u64, 0x646f72616e646f6d, 0x6c7967656e657261, 0x7465646279746573];
    let mut v = [0u64; 4];
    for i in 0..4 { v[i] = k[i & 1] ^ consts[i]; }
    let mut words: Vec<u64> = m.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
    words.push(last_word(m));
    for w in &words { v[3] ^= *w; round_arr(&mut v); round_arr(&mut v); v[0] ^= *w; }
    v[2] ^= 0xff;
    for _ in 0..4 { round_arr(&mut v); }
    v.iter().fold(0, |a, b| a ^ b)
}

// 4. many states side by side in a Vec of arrays, one message each, interleaved
fn sip_vec_interleaved(k0: u64, k1: u64, msgs: &[&[u8]]) -> Vec<u64> {
    let mut states: Vec<[u64; 4]> = msgs.iter().map(|_| {
        [k0 ^ 0x736f6d6570736575, k1 ^ 0x646f72616e646f6d, k0 ^ 0x6c7967656e657261, k1 ^ 0x7465646279746573]
    }).collect();
    let longest = msgs.iter().map(|m| m.len() / 8 + 1).max().unwrap_or(0);
    let mut done = vec![false; msgs.len()];
    for step in 0..=longest {
        for (j, m) in msgs.iter().enumerate() {
            if done[j] { continue; }
            let st = &mut states[j];
            let nwords = m.len() / 8;
            if step < nwords {
                let w = word(m, step * 8);
                st[3] ^= w; round_arr(st); round_arr(st); st[0] ^= w;
            } else {
                let b = last_word(m);
                st[3] ^= b; round_arr(st); round_arr(st); st[0] ^= b;
                st[2] ^= 0xff;
                for _ in 0..4 { round_arr(st); }
                done[j] = true;
            }
        }
    }
    states.iter().map(|v| v[0] ^ v[1] ^ v[2] ^ v[3]).collect()
}

// xorshift128+ (Vigna; a = 23, b = 17, c = 26)
#[inline(never)]
fn xs_next(s: &mut [u64; 2]) -> u64 {
    let mut s1 = s[0];
    let s0 = s[1];
    s[0] = s0;
    s1 ^= s1 << 23;
    s[1] = s1 ^ s0 ^ (s1 >> 17) ^ (s0 >> 26);
    s[1].wrapping_add(s0)
}
struct XorShift { s0: u64, s1: u64 }
impl XorShift {
    fn next(&mut self) -> u64 {
        let mut a = self.s0;
        let b = self.s1;
        self.s0 = b;
        a ^= a << 23;
        self.s1 = a ^ b ^ (a >> 17) ^ (b >> 26);
        self.s1.wrapping_add(b)
    }
}

// splitmix64 with seed 0: 0xe220a8397b1dcdaf, 0x6e789e6aa1b965f4, 0x06c45d188009454f
fn splitmix(state: &Cell<u64>) -> u64 {
    state.set(state.get().wrapping_add(0x9e3779b97f4a7c15));
    let mut z = state.get();
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

// FNV-1a, 64 and 32 bits
fn fnv1a64(m: &[u8]) -> u64 { m.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }
fn fnv1a32(m: &[u8]) -> u32 { m.iter().fold(0x811c9dc5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x01000193)) }
struct Fnv(u64);
impl Hasher for Fnv {
    fn write(&mut self, bytes: &[u8]) { for &b in bytes { self.0 ^= b as u64; self.0 = self.0.wrapping_mul(0x100000001b3); } }
    fn finish(&self) -> u64 { self.0 }
}

// CRC-64/XZ (reflected, poly 0xC96C5795D7870F42, init and xorout all ones): check value 0x995dc9bbdf1939fa
const fn xz_table() -> [u64; 256] {
    let mut t = [0u64; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u64;
        let mut k = 0;
        while k < 8 { c = if c & 1 != 0 { (c >> 1) ^ 0xC96C5795D7870F42 } else { c >> 1 }; k += 1; }
        t[i] = c;
        i += 1;
    }
    t
}
static XZ_CONST: [u64; 256] = xz_table();
fn xz_runtime_table() -> Box<[u64; 256]> {
    let mut t = Box::new([0u64; 256]);
    for i in 0..256 {
        let mut c = bb(i as u64);
        for _ in 0..8 { c = (c >> 1) ^ (0xC96C5795D7870F42 & (c & 1).wrapping_neg()); }
        t[i] = c;
    }
    t
}
fn crc_xz(table: &[u64; 256], crc: &Cell<u64>, m: &[u8]) {
    for &b in m { crc.set(table[((crc.get() ^ b as u64) & 0xff) as usize] ^ (crc.get() >> 8)); }
}
// CRC-64/ECMA-182 (not reflected, poly 0x42F0E1EBA9EA3693, init and xorout 0): check value 0x6c40df5f0b497347
fn crc_ecma_bitwise(m: &[u8]) -> u64 {
    let mut c = 0u64;
    for &b in m {
        c ^= (b as u64) << 56;
        for _ in 0..8 { c = if c >> 63 != 0 { (c << 1) ^ 0x42F0E1EBA9EA3693 } else { c << 1 }; }
    }
    c
}
struct EcmaTable { t: Vec<u64>, crc: u64 }
impl EcmaTable {
    fn new() -> EcmaTable {
        let t = (0..256u64).map(|i| {
            let mut c = i << 56;
            for _ in 0..8 { c = if c & (1 << 63) != 0 { (c << 1) ^ 0x42F0E1EBA9EA3693 } else { c << 1 }; }
            c
        }).collect();
        EcmaTable { t, crc: 0 }
    }
    fn update(&mut self, m: &[u8]) { for &b in m { self.crc = self.t[((self.crc >> 56) as u8 ^ b) as usize] ^ (self.crc << 8); } }
}

fn main() {
    let (k0, k1) = key();
    println!("key {k0:#018x} {k1:#018x}");
    let msg: Vec<u8> = (0..64u8).collect();
    let mut bad = 0;
    for n in 0..64 {
        let m = &msg[..bb(n)];
        let a = sip_locals(k0, k1, m);
        let b = Sip::new(k0, k1).hash(m);
        let c = sip_array([k0, k1], m);
        let mut std = SipHasher::new_with_keys(k0, k1);
        std.write(m);
        let d = std.finish();
        let ok = [a, b, c, d].iter().all(|&x| x == SIP_VECTORS[n]);
        if !ok { bad += 1; }
        println!("sip {n:2} {a:016x} {b:016x} {c:016x} {d:016x} {}", if ok { "ok" } else { "WRONG" });
    }
    let msgs: Vec<&[u8]> = [0usize, 7, 8, 9, 15, 16, 63, 1, 33].iter().map(|&n| &msg[..n]).collect();
    let inter = sip_vec_interleaved(k0, k1, &msgs);
    for (m, h) in msgs.iter().zip(&inter) {
        println!("sip interleaved {:2} {h:016x} {}", m.len(), if *h == SIP_VECTORS[m.len()] { "ok" } else { "WRONG" });
    }
    let s = Sip::new(k0, k1);
    println!("sip struct untouched fields {} {}", s.tag, s.len);
    // a hasher fed in pieces of every split agrees with the whole
    for split in [0usize, 1, 7, 8, 9, 31, 63] {
        let mut h = SipHasher::new_with_keys(k0, k1);
        h.write(&msg[..split]);
        h.write(&msg[split..63]);
        println!("sip split {split:2} {:016x} {}", h.finish(), h.finish() == SIP_VECTORS[63]);
    }

    // xorshift128+: three storages with the same seed must give the same stream
    let seed = [0x0123_4567_89ab_cdefu64, 0xfedc_ba98_7654_3210];
    let mut arr = seed;
    let mut st = XorShift { s0: seed[0], s1: seed[1] };
    let mut boxed: Box<[u64; 2]> = Box::new(seed);
    let mut gens: Vec<[u64; 2]> = (0..4u64).map(|i| [seed[0] ^ i, seed[1].rotate_left(i as u32)]).collect();
    let mut sum = 0u64;
    for i in 0..40 {
        let a = xs_next(&mut arr);
        let b = st.next();
        let c = xs_next(&mut boxed);
        let g = xs_next(&mut gens[i % 4]);
        sum = sum.wrapping_add(a).rotate_left(5) ^ g;
        if i < 12 || i % 8 == 7 { println!("xs {i:2} {a:016x} {} {} gen{} {g:016x}", a == b, a == c, i % 4); }
    }
    println!("xs state {:016x} {:016x} {:016x} {:016x} sum {sum:016x}", arr[0], arr[1], st.s0, st.s1);
    println!("xs gens {:x?}", gens);
    // a xorshift128+ stream summed into u128 and folded back
    let mut acc = 0u128;
    for _ in 0..100 { acc = acc.wrapping_add(st.next() as u128 * 0x1_0000_0001); }
    println!("xs u128 {acc:#x} {:#x}", (acc >> 64) as u64 ^ acc as u64);

    let sm = Cell::new(0u64);
    let want = [0xe220a8397b1dcdafu64, 0x6e789e6aa1b965f4, 0x06c45d188009454f];
    for (i, w) in want.iter().enumerate() { let v = splitmix(&sm); println!("splitmix {i} {v:016x} {}", v == *w); }
    for i in 3..8 { println!("splitmix {i} {:016x}", splitmix(&sm)); }

    let fnv_vectors: [(&str, u64, u32); 3] = [("", 0xcbf29ce484222325, 0x811c9dc5), ("a", 0xaf63dc4c8601ec8c, 0xe40c292c), ("foobar", 0x85944171f73967e8, 0xbf9cf968)];
    for (s, w64, w32) in fnv_vectors {
        let a = fnv1a64(bb(s.as_bytes()));
        let b = fnv1a32(bb(s.as_bytes()));
        let mut h = Fnv(0xcbf29ce484222325);
        h.write(s.as_bytes());
        println!("fnv {s:?} {a:016x} {b:08x} {} {} {}", a == w64, b == w32, h.finish() == w64);
    }
    let mut h = Fnv(0xcbf29ce484222325);
    h.write_u64(0xdead_beef_0000_0001);
    h.write_u32(7);
    h.write_u128(u128::MAX - 5);
    h.write_i64(-2);
    h.write_usize(usize::MAX);
    println!("fnv ints {:016x} {:016x}", h.finish(), fnv1a64(&msg));

    let check = b"123456789";
    let rt = xz_runtime_table();
    println!("crc table same {} {:016x} {:016x} {:016x}", *rt == XZ_CONST, rt[1], rt[128], rt[255]);
    for (name, table) in [("const", &XZ_CONST), ("runtime", &*rt)] {
        let crc = Cell::new(!0u64);
        crc_xz(table, &crc, check);
        let v = !crc.get();
        println!("crc64/xz {name} {v:016x} {}", v == 0x995dc9bbdf1939fa);
        let crc = Cell::new(!0u64);
        crc_xz(table, &crc, &check[..4]);
        crc_xz(table, &crc, &check[4..]);
        println!("crc64/xz {name} in two {:016x}", !crc.get());
    }
    let e = crc_ecma_bitwise(check);
    let mut et = EcmaTable::new();
    et.update(&check[..2]);
    et.update(&check[2..]);
    println!("crc64/ecma {e:016x} {} {:016x} {}", e == 0x6c40df5f0b497347, et.crc, et.crc == e);
    let crc = Cell::new(!0u64);
    crc_xz(&XZ_CONST, &crc, &msg);
    let mut et = EcmaTable::new();
    et.update(&msg);
    println!("crc64 of 0..63 {:016x} {:016x} {:016x}", !crc.get(), et.crc, crc_ecma_bitwise(&msg));
    println!("bad sip vectors {bad}");
}
