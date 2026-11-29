// f64 Display, Debug and exponent forms where 17 digits are needed and the exact value is a tie between two of them:
// Rust rounds up, JS's shortest digits take the even one (found by the torture tests, T08: 100 + 2^-15)
fn main() {
    for b in [0x4059000080000000u64, 0x3ff0000000000001, 0x4000000000000001, 0x7fefffffffffffff, 0x0000000000000001, 0x3fb999999999999a, 0x4024000000000001, 0x41f0000000000001, 0x3e50000000000001] {
        let x = f64::from_bits(b);
        println!("{} {:?} {} {:e}", x, x, -x, x);
    }
    let mut s = 0u64; let mut h = 0x9e3779b97f4a7c15u64;
    for _ in 0..20000 { h ^= h << 13; h ^= h >> 7; h ^= h << 17; let x = f64::from_bits((h >> 2) | 0x3000000000000000); let t = format!("{}", x); s = s.wrapping_mul(31).wrapping_add(t.len() as u64 + t.bytes().map(|c| c as u64).sum::<u64>()); }
    println!("{s}");
}
