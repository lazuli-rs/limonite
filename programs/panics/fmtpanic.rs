// format! of a Display that returns Err: std's panic
use std::fmt;
struct Bad;
impl fmt::Display for Bad {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("x")?; Err(fmt::Error) }
}
fn main() {
    println!("before");
    let s = format!("<{}>", Bad);
    println!("{s}");
}
