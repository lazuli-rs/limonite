// SystemTime before 1970: arithmetic, ordering and duration_since in both directions
use std::time::{Duration, SystemTime, UNIX_EPOCH};
fn main() {
    let t = UNIX_EPOCH - Duration::new(86_400 * 365, 250_000_000);
    println!("{:?}", t.duration_since(UNIX_EPOCH).map_err(|e| e.duration()));
    println!("{:?}", UNIX_EPOCH.duration_since(t));
    println!("{}", t < UNIX_EPOCH);
    let u = t + Duration::from_millis(750);
    println!("{:?} {:?}", u.duration_since(t), UNIX_EPOCH.duration_since(u));
    println!("{:?}", UNIX_EPOCH.checked_sub(Duration::from_secs(u64::MAX)).is_none());
    println!("{:?}", UNIX_EPOCH.checked_add(Duration::from_secs(1 << 40)).is_some());
    let now = SystemTime::now();
    println!("{}", now > UNIX_EPOCH && now.duration_since(t).unwrap() > Duration::from_secs(86_400 * 365 * 50));
}
