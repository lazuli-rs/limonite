// println! of a Display that returns Err: std's panic for printing (not format!'s)
use std::fmt;
struct Bad;
impl fmt::Display for Bad {
    fn fmt(&self, _: &mut fmt::Formatter) -> fmt::Result { Err(fmt::Error) }
}
fn main() {
    println!("before");
    println!("{}", Bad);
    println!("after");
}
