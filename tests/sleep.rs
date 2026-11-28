// thread::sleep blocks for at least the time asked (Atomics.wait under Node), and an Instant a few seconds before now
// exists (Instant counts from far enough back that it does not underflow)
use std::time::{Duration, Instant};

fn main() {
    let a = Instant::now();
    std::thread::sleep(Duration::from_millis(30));
    let e = a.elapsed();
    println!("{} {}", e >= Duration::from_millis(30), e < Duration::from_secs(10));
    std::thread::sleep(Duration::ZERO);
    let back = Instant::now().checked_sub(Duration::from_secs(5));
    println!("{}", back.is_some());
    let b = Instant::now() - Duration::from_secs(3600);
    println!("{}", a.duration_since(b) >= Duration::from_secs(3600));
}
