// container_of: the struct around a field, found from the field's pointer by bytes (found by the torture tests, T22 and
// T03's A10): a field that is a struct, a scalar field of a local, an element of an array field, two levels up; and a
// 64-bit comparison on the right of && that read a field of no struct before the left side was tested
#![allow(unused_imports)]
use std::mem::offset_of;
use std::ptr::null_mut;
mod m_cof7 {
    #![allow(dead_code)]
    use super::*;
    struct Link { n: u32 }
    struct Item { id: u32, link: Link }
    pub fn run() {
    let mut v = vec![Item { id: 1, link: Link { n: 5 } }, Item { id: 2, link: Link { n: 6 } }];
    let l: *mut Link = unsafe { &raw mut (*v.as_mut_ptr().add(1)).link };
    let back = unsafe { &*((l as *mut u8).sub(offset_of!(Item, link)) as *const Item) };
    println!("{}", back.id);
}
}
mod m_cof4 {
    #![allow(dead_code)]
    use super::*;
    struct Item { id: u32, w: u64 }
    pub fn run() {
    let mut x = Item { id: 1, w: 10 };
    unsafe {
        let l = &raw mut x.w;
        let it = (l as *mut u8).sub(offset_of!(Item, w)) as *mut Item;
        println!("{}", (*it).id);
    }
}
}
mod m_a10d {
    #![allow(dead_code)]
    use super::*;
    struct S { a: u8, c: u32 }
    pub fn run() {
    let mut v = S { a: 2, c: 7 };
    let base = &raw mut v;
    unsafe {
        let pc = &raw mut (*base).c;
        let back = pc.byte_sub(offset_of!(S, c)).cast::<S>();
        println!("{}", (*back).a);
    }
}
}
mod m_a10j {
    #![allow(dead_code)]
    use super::*;
    struct S { a: u8, b: [i32; 3] }
    pub fn run() {
    let mut v = vec![S { a: 2, b: [3, 4, 5] }];
    let base = v.as_mut_ptr();
    let p = unsafe { &raw mut (*base).b[1] };
    let back = unsafe { p.byte_sub(offset_of!(S, b) + 4).cast::<S>() };
    println!("{}", unsafe { (*back).a });
}
}
mod m_a10k {
    #![allow(dead_code)]
    use super::*;
    struct Inner { a: u8, c: u32 }
    struct S { x: i32, inner: Inner }
    pub fn run() {
    let mut v = vec![S { x: 1, inner: Inner { a: 2, c: 7 } }];
    let base = v.as_mut_ptr();
    let pc = unsafe { &raw mut (*base).inner.c };
    let outer = unsafe { pc.byte_sub(offset_of!(S, inner) + offset_of!(Inner, c)).cast::<S>() };
    println!("{}", unsafe { (*outer).x });
}
}
mod m_sc3 {
    #![allow(dead_code)]
    use super::*;
    struct Link { prev: *mut Link, next: *mut Link }
    struct Item { id: u32, w: u64, all: Link }
    unsafe fn item(l: *mut Link) -> *mut Item { unsafe { l.byte_sub(offset_of!(Item, all)).cast::<Item>() } }
    pub fn run() {
    let head = Box::into_raw(Box::new(Link { prev: null_mut(), next: null_mut() }));
    let mut items: Vec<Item> = (0..3).map(|i| Item { id: i, w: 10 * i as u64 + 5, all: Link { prev: null_mut(), next: null_mut() } }).collect();
    unsafe {
        let mut last = head;
        for it in items.iter_mut() { let l = &raw mut it.all; (*last).next = l; (*l).prev = last; last = l; }
        (*last).next = head; (*head).prev = last;
        let w = (*item((*head).next)).w.wrapping_mul(std::hint::black_box(3)).rotate_left(1) >> 1;
        let mut at = (*head).prev; let mut n = 0;
        while at != head && (*item(at)).w > w { at = (*at).prev; n += 1; }
        println!("{} {}", n, if at == head { 99 } else { (*item(at)).id });
        let mut at = (*head).prev; let mut n = 0;
        while at != head && (*item(at)).w > 0 { at = (*at).prev; n += 1; }
        println!("{}", n);
    }
}
}
fn main() { m_cof7::run(); m_cof4::run(); m_a10d::run(); m_a10j::run(); m_a10k::run(); m_sc3::run(); }
