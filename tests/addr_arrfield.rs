// The address of an array that is a field (and of its elements) is its owner's plus the field's offset, as natively
// (found by fuzzing: an array is its own pointer in the JS output, so it had an address of its own)
use std::mem::offset_of;

#[derive(Clone, Copy)]
struct S { a: u8, xs: [u32; 4], b: u16, ys: [u128; 2], zs: [bool; 3] }
struct Outer { k: u64, s: S, t: (u8, [i16; 3]) }
enum E { A(u8), B { n: u32, arr: [u64; 2] } }

fn at<T>(p: &T) -> usize { p as *const T as usize }
fn off_in(s: &S) -> (usize, usize, usize) {
    let b = at(s);
    (at(&s.xs) - b, at(&s.xs[3]) - b, s.ys.as_ptr() as usize - b)
}

fn main() {
    let s = S { a: 1, xs: [1, 2, 3, 4], b: 2, ys: [5, 6], zs: [true, false, true] };
    let b = at(&s);
    println!("xs {} {}", at(&s.xs) - b, offset_of!(S, xs));
    println!("xs[2] {} {}", at(&s.xs[2]) - b, offset_of!(S, xs) + 8);
    println!("ys {} {}", at(&s.ys) - b, offset_of!(S, ys));
    println!("ys[1] {} {}", at(&s.ys[1]) - b, offset_of!(S, ys) + 16);
    println!("zs[2] {} {}", at(&s.zs[2]) - b, offset_of!(S, zs) + 2);
    println!("as_ptr {} {}", s.xs.as_ptr() as usize - b, offset_of!(S, xs));
    println!("in a fn {:?} {:?}", off_in(&s), (offset_of!(S, xs), offset_of!(S, xs) + 12, offset_of!(S, ys)));
    // fields inside the array are ordered by address as natively
    println!("ordered {}", (&s.xs[0] as *const u32) < (&s.xs[1] as *const u32));
    println!("a before? {}", (at(&s.a) < at(&s.xs)) == (offset_of!(S, a) < offset_of!(S, xs)));

    let o = Outer { k: 9, s, t: (3, [7, 8, 9]) };
    let ob = at(&o);
    println!("nested {} {}", at(&o.s.xs) - ob, offset_of!(Outer, s) + offset_of!(S, xs));
    println!("tuple {} {}", at(&o.t.1[1]) - ob, offset_of!(Outer, t) + offset_of!((u8, [i16; 3]), 1) + 2);
    println!("k {}", o.k);

    let v = vec![s, s, s];
    let vb = v.as_ptr() as usize;
    println!("vec {} {}", at(&v[1].xs[1]) - vb, std::mem::size_of::<S>() + offset_of!(S, xs) + 4);
    println!("vec elem {} {}", at(&v[2].ys) - at(&v[2]), offset_of!(S, ys));

    let e = E::B { n: 1, arr: [3, 4] };
    let eb = at(&e);
    if let E::B { arr, n } = &e { println!("enum {} {}", at(arr) - eb > 0, *n); }
    if let E::A(x) = E::A(3) { println!("a {}", x); }

    // a reference to an array field as a slice
    let sl: &[u32] = &s.xs[1..];
    println!("slice {} {}", sl.as_ptr() as usize - b, offset_of!(S, xs) + 4);
    // a mutable one written through keeps its address
    let mut m = s;
    let mb = at(&m);
    let p = m.xs.as_mut_ptr();
    unsafe { *p.add(2) = 30; }
    println!("written {} {} {}", m.xs[2], p as usize - mb, offset_of!(S, xs));
}
