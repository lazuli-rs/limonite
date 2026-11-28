fn get(v: &[i32], i: usize) -> i32 { v[i] }
fn main() { println!("before"); let v = vec![1, 2, 3]; println!("{}", get(&v, 7)); }
