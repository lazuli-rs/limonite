// u128 expressions inside functions that mix 64-bit bits, where the backend computes them as four 32-bit limbs.
// The forms are ryu's (a 64x64 product, shifted, added, shifted by a variable amount, cut to 64 bits) and others.
#[inline(never)]
fn mul_shift_64(m: u64, mul: (u64, u64), j: u32) -> u64 {
    let b0 = m as u128 * mul.0 as u128;
    let b2 = m as u128 * mul.1 as u128;
    (((b0 >> 64) + b2) >> (j - 64)) as u64
}
#[inline(never)]
fn umulh(a: u64, b: u64) -> u64 { ((a as u128 * b as u128) >> 64) as u64 }
#[inline(never)]
fn mix(a: u64, b: u64, k: u32) -> u64 {
    let x = (a ^ (a >> 13)).rotate_left(7);
    let y = b.wrapping_mul(0x9e3779b97f4a7c15) ^ (x >> 3);
    let w = ((x as u128) << 64 | y as u128) ^ (y as u128 * 0x1234_5678_9abc_def1);
    let s = (w + (x as u128 * x as u128)) >> (k & 127);
    (s as u64) ^ ((w >> 64) as u64) ^ ((s >> 32) as u64)
}
#[inline(never)]
fn signed_wide(a: i32, b: u64) -> u64 {
    let x = b.rotate_left(11) ^ (b >> 5);
    ((a as u128).wrapping_mul(x as u128) >> 40) as u64 ^ x
}
fn main() {
    let mut h = 0u64;
    let mut s = 0x243f6a8885a308d3u64;
    for i in 0..2000u32 {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        let t = s.rotate_left(i % 64);
        let j = 64 + (i % 64);
        h = h.rotate_left(3) ^ mul_shift_64(s, (t, s ^ t), j) ^ umulh(s, t) ^ mix(s, t, i) ^ signed_wide(i as i32 - 1000, s);
    }
    println!("{h:x}");
    println!("{} {} {}", umulh(u64::MAX, u64::MAX), mul_shift_64(u64::MAX, (u64::MAX, u64::MAX), 127), signed_wide(-1, u64::MAX));
}
