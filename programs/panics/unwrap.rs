fn first(v: &[i32]) -> Option<&i32> { v.first() }
fn main() { println!("before"); println!("{}", first(&[]).unwrap()); }
