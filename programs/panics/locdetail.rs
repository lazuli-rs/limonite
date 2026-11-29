// rustc-flags: -Zlocation-detail=none
// a panic with `-Zlocation-detail=none` prints `<redacted>:0:0` for its location (tests/locdetail.rs)
fn first(v: &[i32]) -> Option<&i32> { v.first() }
fn main() { println!("before"); println!("{}", first(&[]).unwrap()); }
