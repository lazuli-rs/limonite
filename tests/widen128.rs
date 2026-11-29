// A 64-bit value widened into a 128-bit &, | or ^ whose other operand is wider (found by fuzz/run.mjs, seeds 79 and
// 721): a widening cast is no code in JS, and the 64-bit split (compiler/src/pairs.rs) took the whole operation for a
// 64-bit one, dropping the other operand's high bits.
#[inline(never)] fn id<T>(x: T) -> T { x }
fn main() {
    // seed 79, reduced: a float saturated to i128, XOR a u64
    let v0: u64 = (3710957605u64.reverse_bits() & 418463878u64).rotate_left(13);
    let v8: i128 = (((f64::MAX - 123.456f64).max(123.456f64) as i128) ^ (v0 as i128));
    println!("{v8}");
    // seed 721, reduced: a u64 widened, XOR negative i128s, rotated as 128 bits
    let v3: u64 = 3256341311u64.wrapping_add(300642639397212416u64);
    for i in 0..4u32 { println!("{}", ((v3 as i128) ^ (2042132714i128 ^ (-891324301i128))).rotate_left(i % 128)); }
    // the same at run time
    let (u, big): (u64, i128) = (id(18419564136025259509), id(f64::MAX) as i128);
    println!("{} {} {}", big ^ (u as i128), (u as i128) & big, (u as i128) | (big >> 70));
    let s: i64 = id(-1318);
    println!("{}", ((s as i128) ^ (-891324301i128)).rotate_left(3));
    // two widened 64-bit values of different signedness: their XOR needs more than 64 bits
    let (a, b): (u64, i64) = (id(1 << 63), id(-1));
    println!("{} {} {}", (a as i128) ^ (b as i128), (a as i128) & (b as i128), (a as i128) | (b as i128));
    // and the cases that stay 64-bit: same signedness, with a literal or a small number
    let (c, d): (u64, u64) = (id(u64::MAX), id(12345));
    println!("{} {} {}", (c as u128) ^ (d as u128), (c as u128) & 0xffff_0000, (c as i128) ^ (id(7u32) as i128));
}
