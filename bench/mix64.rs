use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;
struct Rng { s: u64 }
impl Rng { fn next(&mut self) -> u64 { let mut x = self.s; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.s = x; x } }
fn fnv(b: &[u8]) -> u64 { let mut h = 0xcbf29ce484222325u64; for &x in b { h ^= x as u64; h = h.wrapping_mul(0x100000001b3); } h }
fn main() {
    let mut r = Rng { s: 0x2545F4914F6CDD1D }; let mut t = 0u64;
    for _ in 0..3_000_000 { t = t.wrapping_add(r.next()); }
    let buf: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
    for _ in 0..3000 { t ^= fnv(&buf); t = t.rotate_left(1); }
    println!("{t:x}");
}
