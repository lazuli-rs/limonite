use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::hint::black_box as bb;
struct XorShift { s: u64 }
impl XorShift { fn next(&mut self) -> u64 { let mut x = self.s; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.s = x; x } }
struct Xoshiro { s: [u64; 4] }
impl Xoshiro { fn next(&mut self) -> u64 { let r = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9); let t = self.s[1] << 17; self.s[2] ^= self.s[0]; self.s[3] ^= self.s[1]; self.s[1] ^= self.s[2]; self.s[0] ^= self.s[3]; self.s[2] ^= t; self.s[3] = self.s[3].rotate_left(45); r } }
fn splitmix(state: &mut u64) -> u64 { *state = state.wrapping_add(0x9E3779B97F4A7C15); let mut z = *state; z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB); z ^ (z >> 31) }
fn fnv(b: &[u8]) -> u64 { let mut h = 0xcbf29ce484222325u64; for &x in b { h ^= x as u64; h = h.wrapping_mul(0x100000001b3); } h }
fn crc64(b: &[u8]) -> u64 { let mut c = !0u64; for &x in b { c ^= (x as u64) << 56; for _ in 0..8 { c = if c >> 63 == 1 { (c << 1) ^ 0x42F0E1EBA9EA3693 } else { c << 1 }; } } !c }
fn murmur(mut k: u64) -> u64 { k ^= k >> 33; k = k.wrapping_mul(0xff51afd7ed558ccd); k ^= k >> 33; k = k.wrapping_mul(0xc4ceb9fe1a85ec53); k ^= k >> 33; k }
fn wymix(a: u64, b: u64) -> u64 { let r = (a as u128) * (b as u128); (r as u64) ^ ((r >> 64) as u64) }
fn zigzag(n: i64) -> u64 { ((n << 1) ^ (n >> 63)) as u64 }
fn unzig(n: u64) -> i64 { ((n >> 1) as i64) ^ -((n & 1) as i64) }
fn varint(mut n: u64, out: &mut Vec<u8>) { while n >= 0x80 { out.push((n as u8 & 0x7f) | 0x80); n >>= 7; } out.push(n as u8); }
fn unvarint(b: &[u8]) -> u64 { let mut r = 0u64; for (i, x) in b.iter().enumerate() { r |= ((x & 0x7f) as u64) << (7 * i as u32); } r }
fn signed_mix(a: i64, b: i64) -> i64 { let x = a ^ (b >> 5); let y = (x << 3).wrapping_sub(b ^ a); if y < x { y >> 2 } else { x.wrapping_mul(y) ^ (a & !b) } }
fn bitboard(mut b: u64) -> (u32, u64, u64) { let mut n = 0; let mut acc = 0u64; while b != 0 { let i = b.trailing_zeros(); acc = acc.rotate_left(1) ^ (1u64 << i); b &= b - 1; n += 1; } (n, acc, acc.reverse_bits()) }
fn pack(a: u32, b: u32) -> u64 { ((a as u64) << 32) | b as u64 }
fn cmp_mix(a: u64, b: u64) -> u32 { let x = (a ^ b) & (a | 0xff00) ^ (b >> 1); let mut r = 0; if x < a { r |= 1 } if x >= b { r |= 2 } if x == a { r |= 4 } if x > 0x8000_0000_0000_0000 { r |= 8 } r }
fn h<T: Hash + ?Sized>(t: &T) -> u64 { let mut s = DefaultHasher::new(); t.hash(&mut s); s.finish() }
fn main() {
    let mut x = XorShift { s: 0x2545F4914F6CDD1D }; for _ in 0..5 { println!("{}", x.next()); }
    let mut o = Xoshiro { s: [1, 2, 3, 4] }; for _ in 0..8 { println!("{:x}", o.next()); }
    let mut s = 42; for _ in 0..5 { println!("{:016x}", splitmix(&mut s)); }
    println!("{:x} {:x} {:x}", fnv(b""), fnv(b"hello"), fnv("héllo wörld".as_bytes())); println!("{:x} {:x}", crc64(b"123456789"), crc64(b""));
    for v in [0u64, 1, 0xffff_ffff, 0x1_0000_0000, u64::MAX, 1 << 63, 0x0123_4567_89ab_cdef] { let v = bb(v); println!("{:x} {:x} {} {} {:?}", murmur(v), wymix(v, 0x9E3779B97F4A7C15), zigzag(v as i64), unzig(v), bitboard(v)); let mut b = vec![]; varint(v, &mut b); println!("{b:?} {}", unvarint(&b) == v); println!("{} {} {}", cmp_mix(v, 12345), cmp_mix(v, v.wrapping_mul(3)), cmp_mix(!v, v)); for n in [0u32, 1, 31, 32, 33, 63] { let n = bb(n); println!("{} {} {} {} {}", v << n, v >> n, (v as i64) >> n, v.rotate_left(n), v.rotate_right(n)); } println!("{} {} {} {}", (v << 1) ^ (v >> 1), (v << 32) ^ (v >> 32), (v << 33) ^ (v >> 33) ^ 1, ((v as i64) >> 33) ^ ((v as i64) >> 32) ^ ((v as i64) >> 31)); }
    for a in [0i64, 1, -1, i64::MAX, i64::MIN, 123456789012345, -987654321098765] { for b in [1i64, -1, 77, i64::MIN, 1 << 40] { println!("{} {}", signed_mix(bb(a), bb(b)), signed_mix(bb(b), bb(a))); } }
    println!("{} {}", pack(bb(0xffff_ffff), bb(0x8000_0000)), pack(bb(1), bb(2)) ^ pack(3, 4) ^ (pack(5, 6) >> 3));
    println!("{:x} {:x} {:x} {:x} {:x}", h("hello"), h(&12345u32), h(&u64::MAX), h(&(1u8, "two", [3i64, 4])), h(&vec!["a", "bc", "def"])); println!("{:x} {:x}", h(&'x'), h(&Some(-5i128)));
    let long: String = (0..100).map(|i| (b'a' + i % 26) as char).collect(); for n in [0, 1, 7, 8, 9, 15, 16, 17, 63, 64, 65, 100] { println!("{:x}", h(&long[..n])); }
    let mut tot = 0u64; let mut g = XorShift { s: 99 }; for i in 0..2000u64 { let a = g.next(); tot = tot.rotate_left((i % 64) as u32) ^ a.wrapping_mul(i | 1).wrapping_sub(a >> 3); } println!("{tot:x}");
}
