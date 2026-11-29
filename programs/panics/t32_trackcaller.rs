// T32 (docs/TORTURE.md): nested #[track_caller] functions and methods (generic, trait, through Option/Result unwrap): the panic's location is the outermost caller's
use std::panic::Location;

#[track_caller]
fn here() -> (u32, u32) { let l = Location::caller(); (l.line(), l.column()) }
#[track_caller]
fn level1<T: std::fmt::Debug>(v: Option<T>) -> T { level2(v) }
#[track_caller]
fn level2<T: std::fmt::Debug>(v: Option<T>) -> T { let _ = here(); level3(v) }
#[track_caller]
fn level3<T: std::fmt::Debug>(v: Option<T>) -> T { v.unwrap() }

trait Fetch { fn fetch(&self, i: usize) -> u32; }
struct Table(Vec<Option<u32>>);
impl Fetch for Table {
    #[track_caller]
    fn fetch(&self, i: usize) -> u32 { level1(self.0.get(i).copied().flatten()) }
}
#[track_caller]
fn parse_all(xs: &[&str]) -> Vec<i32> { xs.iter().map(|s| s.parse::<i32>().unwrap_or(-1)).collect() }
#[track_caller]
fn checked(r: Result<u8, String>) -> u8 { r.expect("checked value") }

fn main() {
    // where each tracked call reports, without panicking
    let a = here();
    let b = { #[track_caller] fn wrap() -> (u32, u32) { here() } wrap() };
    println!("here {:?} {:?} differ {}", a, b, a != b);
    let t = Table(vec![Some(1), None, Some(3)]);
    println!("fetch {} {}", t.fetch(0), t.fetch(2));
    println!("parse {:?}", parse_all(&["1", "x", "-7"]));
    println!("checked {}", checked(Ok(9)));
    println!("level1 {:?}", level1(Some("ok")));
    // through a trait object: the vtable call loses nothing
    let d: &dyn Fetch = &t;
    println!("dyn fetch {}", d.fetch(0));
    // the panic: None at index 1, reported at the line below
    let n = std::hint::black_box(1);
    println!("about to fetch {}", n);
    println!("{}", d.fetch(n));
}
