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
struct Loud;
impl fmt::Display for Loud {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { println!("Loud ran"); f.write_str("!") }
}
struct Nested;
impl fmt::Display for Nested {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "[{}{}]", Good(1), Bad) }
}

// Arguments made in one place and written in another: the error still reaches write
#[inline(never)]
fn emit(w: &mut String, a: fmt::Arguments) -> fmt::Result { w.write_fmt(a) }
#[inline(never)]
fn twice(w: &mut String, a: fmt::Arguments) -> (fmt::Result, fmt::Result) { (w.write_fmt(a), w.write_fmt(a)) }
#[inline(never)]
fn shown(a: fmt::Arguments) -> String { let mut s = String::new(); let r = fmt::write(&mut s, a); format!("{r:?} {s:?} {:?}", a.as_str()) }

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
    println!("{:?}", emit(&mut String::new(), format_args!("x{}y", Bad)));
    println!("{:?}", twice(&mut String::new(), format_args!("{}", Bad)));
    let mut s = String::new();
    println!("{:?} {:?}", emit(&mut s, format_args!("{}{}", 1, Good(2))), s);
    // formatting stops at the first error: Loud never runs
    println!("{:?}", write!(String::new(), "{}{}", Bad, Loud));
    println!("{}", shown(format_args!("{}", Good(8))));
    println!("{}", shown(format_args!("plain")));
    // an Arguments that failed, written inside another's Display
    println!("{:?}", write!(String::new(), "{}", format_args!("{}", Bad)));
}
