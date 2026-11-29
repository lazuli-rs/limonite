// Addresses of references to plain values within one function (docs/REFERENCES.md, step 3): two borrows of one
// local, a copy of a reference, a reborrow, and a reference passed through an Option. Prints only comparisons and
// offsets: addresses differ between runs and targets.
use std::ptr;

fn main() {
    let x = 5u32;
    let y = 5u32;
    // two borrows of one place are one address; equal values elsewhere are not
    let (p1, p2, p3) = (&x as *const u32, &x as *const u32, &y as *const u32);
    println!("{} {}", p1 == p2, p1 == p3);
    // a copy of a reference, and a reborrow of that
    let a = &x;
    let b = a;
    let c = &*b;
    println!("{} {} {}", ptr::eq(c, &x), ptr::eq(b, a), ptr::eq(c, &y));
    // through an Option
    let o = if x > 3 { Some(&x) } else { None };
    if let Some(r) = o { println!("{} {}", ptr::eq(r, &x), *r) }
    // into an array, by index
    let v = [1u32, 2, 3];
    let e = &v[2];
    let f = e;
    println!("{}", (f as *const u32 as usize - v.as_ptr() as usize) / 4);
}
