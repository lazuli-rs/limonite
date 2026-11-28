fn check(n: i32) { if n > 2 { panic!("too big: {n}"); } println!("{n} ok"); }
fn main() { for i in 0..5 { check(i); } }
