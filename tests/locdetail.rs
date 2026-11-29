// rustc-flags: -Zlocation-detail=line
// Rust's own opt-in for smaller panics: `-Zlocation-detail` leaves the file (`<redacted>`) or a line or column (0)
// out of every location, `Location::caller()` and panics alike, and the JS prints what the native build prints.
use std::panic::Location;

#[track_caller]
fn here() -> &'static Location<'static> { Location::caller() }

#[track_caller]
fn twice() -> (u32, u32) { (here().line(), Location::caller().line()) }

fn main() {
    let l = here();
    println!("{} {} {}", l.file(), l.line(), l.column());
    println!("{:?}", Location::caller());
    println!("{l}");
    let (a, b) = twice();
    println!("{a} {b}");
    let v: Vec<u32> = (0..4).collect();
    println!("{:?}", v.get(9));
}
