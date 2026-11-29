// A 64-bit value widened into a 128-bit comparison with a wider value (found by fuzzing: pairs.rs compared them as
// 64-bit pairs, the wider one cut to its low 64 bits)
use std::hint::black_box;

#[inline(never)]
fn mix(a: u64) -> u64 { a.wrapping_mul(0x9e3779b97f4a7c15).rotate_left(5) }

fn main() {
    let mut s = 0u64;
    for i in 0..40u64 { s = s.wrapping_add(mix(i)); }
    let w: i128 = black_box(85148100051533824i128).rotate_left(68);
    let n: i128 = black_box(-5i128) << 80;
    let u: u128 = black_box(1u128 << 70) + 3;
    let lo: i128 = (s as i128) + (1i128 << 64);
    println!("{} {} {} {}", (s as i128) < w, (s as i128) >= n, (s as u128) < u, (s as i128) == lo);
    println!("{} {}", (s as i128) == lo - (1i128 << 64), (s as u128) != u - 3);
    let t: i64 = black_box(-7);
    println!("{} {} {}", (t as i128) < n, (t as i128) > -(1i128 << 100), ((t as i128) & 0xff) == 0xf9);
    let x: i128 = black_box(1i128 << 64) | (s as i128 & 0xffff_ffff);
    println!("{} {}", (s as i128) < x, (x as u64) == (s & 0xffff_ffff));
}
