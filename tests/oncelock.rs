// A static OnceLock filled on first use (minijinja's small-integer cache), and LazyLock.
use std::sync::{LazyLock, OnceLock};
fn small(v: u64) -> Option<&'static str> {
    static CACHE: OnceLock<Vec<Box<str>>> = OnceLock::new();
    if v >= 100 { return None }
    let c = CACHE.get_or_init(|| (0..100).map(|n| n.to_string().into_boxed_str()).collect());
    Some(c[v as usize].as_ref())
}
static NAMES: LazyLock<Vec<String>> = LazyLock::new(|| vec!["x".into(), "y".into()]);
fn main() {
    println!("{:?} {:?} {:?} {:?}", small(0), small(99), small(100), small(42));
    println!("{:?} {}", *NAMES, NAMES.len());
    let local = OnceLock::new();
    println!("{:?} {:?}", local.get(), local.get_or_init(|| 5u8));
    println!("{:?}", local.set(6));
}
