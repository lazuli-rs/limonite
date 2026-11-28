// 64- and 128-bit integers to f32 round once (to nearest, ties to even), not via f64 first.
use std::hint::black_box as bb;
fn main() {
    let xs: [u64; 6] = [18014397435740160, 18014398509481985, u64::MAX, 0x8000_0080_0000_0001, 0x0000_0100_0000_8001, 123456789123456789];
    for x in xs { let x = bb(x); println!("{} {} {}", x as f32, (x as i64) as f32, (x as f64) as f32) }
    let ys: [u128; 3] = [u128::MAX, (1 << 127) + (1 << 103) + 1, 0x1_0000_0100_0000_0000_0000_0001];
    for y in ys { let y = bb(y); println!("{} {} {}", y as f32, (y as i128) as f32, y as f64) }
}
