fn div(a: i32, b: i32) -> i32 { a / b }
fn main() { println!("{}", div(7, 2)); println!("{}", div(7, std::hint::black_box(0))); }
