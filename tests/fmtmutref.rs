// {} and {:?} of a &mut to a number or bool print the value (found by the torture tests, T04: the format fast path
// looked through the &mut, a pointer, and printed it as [object Object])
use std::fmt::Debug;
fn show<T: Debug>(p: &mut T) { println!("{:?}", p); }
fn main() {
    let mut n = 7i32; let r = &mut n; *r += 1; println!("{:?} {}", r, r);
    let mut s = 2.5f64; show(&mut s);
    let mut v = vec![1u8]; let rv = &mut v; println!("{:?}", rv);
    let mut b = true; let rb = &mut b; println!("{} {:>6}", rb, rb);
}
