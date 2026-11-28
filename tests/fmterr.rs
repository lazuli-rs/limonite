// a Display that fails: write! returns the error (the text written before the failure is not compared: here
// none of it is written, natively the part before it is)
use std::fmt::{self, Write};

struct Bad;
impl fmt::Display for Bad {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("par")?; Err(fmt::Error) }
}
struct Good(u32);
impl fmt::Display for Good {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "<{}>", self.0) }
}
struct Nested;
impl fmt::Display for Nested {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "[{}{}]", Good(1), Bad) }
}

fn main() {
    let mut s = String::new();
    println!("{:?}", write!(s, "a{}b", Bad));
    s.clear();
    println!("{:?} {:?}", write!(s, "{} {}", Good(3), Good(4)), s);
    s.clear();
    println!("{:?}", write!(s, "{}", Nested));
    s.clear();
    println!("{:?}", write!(s, "{:>8}", Bad));
    s.clear();
    println!("{:?} {:?}", write!(s, "{}-{}", Good(5), 6), s);
    println!("{:?}", fmt::write(&mut String::new(), format_args!("{}", Bad)));
}
