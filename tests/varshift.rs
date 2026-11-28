// 64-bit shifts by a variable amount (0..=63), in functions that work on 32-bit halves: u64 and i64, left and right
#[inline(never)]
fn mix(x: u64, y: i64, n: u32) -> (u64, u64, i64, i64) {
    let a = (x << n) ^ (x >> 7).rotate_left(3);
    let b = (x >> n) ^ (x << 9);
    let c = (y << n) ^ (y >> 2);
    let d = y >> n;
    (a, b, c, d)
}
fn main() {
    let xs = [0u64, 1, 0x8000_0000_0000_0001, 0x0123_4567_89ab_cdef, u64::MAX, 0xffff_0000_ffff_0000];
    let ys = [0i64, 1, -1, i64::MIN, i64::MAX, -0x1234_5678_9abc_def0];
    let mut t = 0u64;
    for (i, &x) in xs.iter().enumerate() {
        for n in 0..64 {
            let (a, b, c, d) = mix(x, ys[i], n);
            t = t.rotate_left(5) ^ a ^ b.wrapping_mul(3) ^ (c as u64) ^ ((d as u64) << 1);
            if n % 21 == 0 { println!("{x:x} {n}: {a:x} {b:x} {c} {d}") }
        }
    }
    println!("{t:x}");
}
