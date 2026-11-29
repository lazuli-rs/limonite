// Pointers through map_addr and with_addr (tagged pointers), found by the torture tests, T24: a field write through
// one was lost (a byte view's layout was a new object each time, so the cast back was a decoded copy), a tagged
// pointer untagged later stacked two byte views, one moved to another element went past its struct's bytes, and
// NonNull::addr was refused
#[allow(unused_imports)]
use std::hint::black_box;
mod m_t7 {
    use super::*;
    struct C { a: u32, b: u16 }
    pub fn run() {
    let mut x = C { a: 5, b: 6 };
    let q = (&raw mut x).map_addr(|a| a);
    unsafe { (*q).a += 1; }
    println!("{} {}", x.a, x.b);
}
}
mod m_tag6 {
    use super::*;
    #[derive(Clone, Copy, Debug)]
    struct C { a: u32, b: u16 }
    pub fn run() {
    let mut arr = [C { a: 1, b: 10 }, C { a: 2, b: 20 }];
    let base: *mut C = arr.as_mut_ptr();
    let p = unsafe { base.add(1) }.map_addr(|a| a);
    unsafe { (*p).b += 1; }
    println!("{:?}", arr);
    let mut x = C { a: 5, b: 6 };
    let q = (&raw mut x).map_addr(|a| a | 1).map_addr(|a| a & !1);
    unsafe { (*q).a += 1; }
    println!("{:?}", x);
}
}
mod m_tag10 {
    use super::*;
    #[repr(align(8))]
    #[derive(Clone, Copy, Debug)]
    struct C8 { a: u32, b: u16 }
    pub fn run() {
    let arr = [C8 { a: 1, b: 10 }, C8 { a: 2, b: 20 }];
    let base: *const C8 = arr.as_ptr();
    let t = std::hint::black_box(unsafe { base.add(1) }.map_addr(|a| a | 3));
    let p = t.map_addr(|a| a & !7);
    println!("{:?}", unsafe { *p });
}
}
mod m_tag3 {
    use super::*;
    #[repr(align(8))]
    #[derive(Clone, Copy)]
    struct C8 { a: u32 }
    pub fn run() {
    let arr = [C8 { a: 1 }, C8 { a: 2 }, C8 { a: 3 }];
    let base: *const C8 = arr.as_ptr();
    let p = unsafe { base.add(2) }.map_addr(|a| a);
    println!("{}", unsafe { (*p).a });
    println!("{}", unsafe { p.offset_from(base) });
}
}
mod m_nnaddr {
    use super::*;

    pub fn run() {
    let mut x = 5u32;
    let p = std::ptr::NonNull::from(&mut x);
    println!("{}", p.addr().get() % 4);
}
}
fn main() { m_t7::run(); m_tag6::run(); m_tag10::run(); m_tag3::run(); m_nnaddr::run(); }
