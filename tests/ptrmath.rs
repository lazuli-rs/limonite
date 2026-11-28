// Pointer arithmetic on addresses and tagged pointers.
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

struct Node { v: u32, next: Option<Box<Node>> }

fn main() {
    // addresses with no allocation behind them move by whole elements
    let d = ptr::NonNull::<u32>::dangling().as_ptr();
    println!("{} {} {}", d as usize, d.wrapping_add(3) as usize, unsafe { d.wrapping_add(5).offset_from(d) });
    let w = ptr::without_provenance::<u64>(8);
    println!("{} {}", w.wrapping_add(2) as usize, w.wrapping_sub(1) as usize);
    let z = ptr::null::<u16>().wrapping_add(7);
    println!("{} {}", z as usize, z.is_null());

    // a pointer with tag bits in its low end, the way lock-free code stores state
    let mut n = Box::new(Node { v: 41, next: Some(Box::new(Node { v: 1, next: None })) });
    let p: *mut Node = &mut *n;
    for tag in 0..4usize {
        let t = p.map_addr(|a| a | tag);
        println!("tag {} -> {}", t.addr() & 3, t.addr() & !3 == p.addr());
        let back = t.map_addr(|a| a & !3);
        unsafe { (*back).v += 1 }
        println!("same {} v {}", ptr::eq(back, p), unsafe { (*back).v });
    }
    let cell = AtomicPtr::new(p.map_addr(|a| a | 1));
    let old = cell.swap(p.map_addr(|a| a | 2), Ordering::AcqRel);
    println!("old tag {} new tag {}", old.addr() & 3, cell.load(Ordering::Acquire).addr() & 3);
    let q = cell.load(Ordering::Acquire).map_addr(|a| a & !3);
    println!("{} {}", unsafe { (*q).v }, unsafe { (*q).next.as_ref().unwrap().v });

    // one past the end of an object, then back
    let x = 7u64;
    let past = (&x as *const u64).wrapping_add(1);
    println!("{} {}", unsafe { past.offset_from(&x) }, unsafe { *past.wrapping_sub(1) });

    // the same place reached through casts to other element types
    let mut v: Vec<u32> = vec![10, 20, 30, 40];
    let a = v.as_mut_ptr();
    let b = unsafe { a.cast::<u8>().add(8).cast::<u32>() };
    println!("{} {} {}", ptr::eq(b, unsafe { a.add(2) }), unsafe { b.offset_from(a) }, unsafe { *b });
    let c = unsafe { a.cast::<u16>().add(2) };
    println!("{} {}", unsafe { c.offset_from(a.cast::<u16>()) }, ptr::eq(c.cast::<u32>(), unsafe { a.add(1) }));

    // through an integer and back (exposed provenance), with a tag bit, the way the bytes crate stores its buffer
    let mut buf = vec![1u8, 2, 3, 4, 5, 6].into_boxed_slice();
    let p = buf.as_mut_ptr();
    let tagged = (p as usize | 1) as *mut u8;
    let back = (tagged as usize & !1) as *mut u8;
    let data = unsafe { p.add(2) };
    println!("{} {} {}", unsafe { data.offset_from(back) }, unsafe { *back.add(5) }, ptr::eq(back, p));
    let b = Box::into_raw(Box::new(Node { v: 9, next: None }));
    let again = (b as usize) as *mut Node;
    println!("{} {}", unsafe { (*again).v }, ptr::eq(again, b));
    unsafe { drop(Box::from_raw(again)) };
}
