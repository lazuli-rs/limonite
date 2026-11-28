// Instant and SystemTime: the clocks move forward, and SystemTime is after 2020
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn main() {
    let a = Instant::now();
    let mut x = 0u64;
    for i in 0..200_000u64 { x = x.wrapping_mul(31).wrapping_add(i) }
    let b = Instant::now();
    println!("{} {}", b >= a, x % 7);
    let e = b.duration_since(a);
    println!("{}", e < Duration::from_secs(60));
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    println!("{}", since.as_secs() > 1_577_836_800);
    println!("{}", (a + Duration::from_millis(5)).duration_since(a).as_millis());
    let t = SystemTime::now();
    println!("{}", t.elapsed().unwrap() < Duration::from_secs(60));
}
