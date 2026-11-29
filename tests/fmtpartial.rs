// write! into a String when a Display returns Err partway: the text before the failure is kept, the arguments after
// it aren't formatted (their Display isn't called), and formatting goes on normally afterwards (rt.js `$f`, `$fmtTo`).
use std::fmt::{self, Display, Write};
use std::cell::Cell;
struct Bad;
impl Display for Bad { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("part")?; Err(fmt::Error) } }
struct Good(u32);
impl Display for Good { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "<{}>", self.0) } }
thread_local! { static CALLS: Cell<u32> = const { Cell::new(0) }; }
struct Counted;
impl Display for Counted { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { CALLS.with(|c| c.set(c.get() + 1)); f.write_str("c") } }
struct Nested;
impl Display for Nested { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "[{}|{}]", Good(5), Bad) } }
fn main() {
    let mut s = String::from(">");
    let r = write!(s, "a{}b{}c", Good(1), Bad);
    println!("{:?} {:?}", r, s);
    let mut t = String::new();
    let r2 = write!(t, "{}{}", Bad, Good(2));
    println!("{:?} {:?}", r2, t);
    let mut u = String::new();
    let r3 = u.write_fmt(format_args!("x{:>5}y", Bad));
    println!("{:?} {:?}", r3, u);
    // the arguments after the failure aren't formatted
    let mut w = String::new();
    let r4 = write!(w, "{}{}{}", Counted, Bad, Counted);
    println!("{:?} {:?} {}", r4, w, CALLS.with(|c| c.get()));
    // nested: a Display that formats another failing one
    let mut x = String::new();
    let r5 = write!(x, "<{}>", Nested);
    println!("{:?} {:?}", r5, x);
    // and formatting goes on normally after a failure
    let mut y = String::new();
    let r6 = write!(y, "{} {}", Good(3), Counted);
    println!("{:?} {:?} {}", r6, y, CALLS.with(|c| c.get()));
    println!("{}", format!("{}-{}", Good(4), 5));
}
