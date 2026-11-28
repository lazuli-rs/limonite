// -0.0 + 0.0 is +0.0 (ordered-float's canonical bits), for f32 and f64, through hashing too
use std::hash::{BuildHasher, Hash, Hasher};
#[inline(never)]
fn canon32(x: f32) -> u32 { (x + 0.0).to_bits() }
#[inline(never)]
fn canon64(x: f64) -> u64 { (x + 0.0).to_bits() }
fn main() {
    println!("{:x} {:x} {:x} {:x}", canon32(-0.0), canon32(0.0), canon64(-0.0), canon64(0.0));
    println!("{:x} {:x}", (-0.0f32).to_bits(), (-0.0f64).to_bits());
    let s = std::collections::hash_map::RandomState::new();
    let (mut a, mut b) = (s.build_hasher(), s.build_hasher());
    canon32(0.0).hash(&mut a);
    canon32(-0.0).hash(&mut b);
    println!("{}", a.finish() == b.finish());
    let neg = std::hint::black_box(-0.0f32);
    println!("{} {}", (neg + 0.0).is_sign_negative(), (neg - 0.0).is_sign_negative());
}
