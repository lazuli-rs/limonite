// A whole local written through a raw pointer (or assigned whole), with raw pointers into its fields: they see the new
// value, as natively the local's memory is written (found by the torture tests, T03's A5: the local's JS object was
// replaced, and the pointers kept the old one's arrays). Fields that are arrays and structs are written in place too.
#[derive(Debug, Clone, PartialEq)]
struct Inner { a: u8, b: [i32; 3] }
#[derive(Debug, Clone, PartialEq)]
struct S { x: i32, inner: Inner, w: [u16; 2], name: String }
fn s(n: i32) -> S { S { x: n, inner: Inner { a: n as u8, b: [n, -n, n * n] }, w: [n as u16, 7], name: format!("s{n}") } }

fn main() {
    let mut v = s(1);
    let base = &raw mut v;
    unsafe {
        let px = &raw mut (*base).x;
        let pb1 = &raw mut (*base).inner.b[1];
        let pa = &raw mut (*base).inner.a;
        let pw = &raw mut (*base).w[0];
        println!("before {} {} {} {}", *px, *pb1, *pa, *pw);
        base.write(s(7));
        println!("after write {} {} {} {}", *px, *pb1, *pa, *pw);
        *base = s(9);
        println!("after assign {} {} {} {}", *px, *pb1, *pa, *pw);
        *pb1 = 100;
        (*base).inner.b[2] += 1;
        println!("{:?}", *base);
    }
    println!("{:?}", v);
    // a plain local reassigned while a raw pointer into it is kept
    let mut arr = [1u8, 2, 3];
    let p = &raw mut arr[2];
    arr = [4, 5, 6];
    unsafe { *p += 10; }
    println!("{:?}", arr);
}
