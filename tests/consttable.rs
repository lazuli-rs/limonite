// A const table used by value: looked up often (made once), and copied then changed (the copy is its own).
const RANK: [u8; 32] = [9, 3, 7, 1, 4, 8, 2, 6, 5, 0, 11, 15, 13, 12, 14, 10, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16];
const WIDE: [u64; 16] = [1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144, 233, 377, 610, 987, 1597];
fn rank(b: u8) -> u8 { RANK[(b & 31) as usize] }
fn main() {
    let mut s = 0u32;
    for i in 0..10_000u32 { s = s.wrapping_mul(31).wrapping_add(rank(i as u8) as u32) }
    let mut mine = RANK;
    mine[0] = 99;
    let again = RANK;
    let w = WIDE.iter().sum::<u64>();
    println!("{s} {} {} {} {}", mine[0], again[0], RANK[0], w);
}
