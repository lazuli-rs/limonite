// T03 (docs/TORTURE.md): DESIGN 3.1's aliasing table, the rows that are Miri-clean (A5-A7, A10, A12, A13, A15-A20), one section each
use std::cell::{Cell, UnsafeCell};
use std::mem::{self, offset_of, ManuallyDrop, MaybeUninit};
use std::ptr;

#[derive(Debug, Clone, PartialEq)]
struct Inner { a: u8, b: [i32; 3] }
#[derive(Debug, Clone, PartialEq)]
struct S { x: i32, y: u64, inner: Inner, z: f32 }
fn s(n: i32) -> S { S { x: n, y: n as u64 * 1_000_000_007, inner: Inner { a: n as u8, b: [n, -n, n * n] }, z: n as f32 / 4.0 } }

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
struct Point { x: i32, y: i32 }

// A5: a raw field pointer survives a raw write of the whole struct, and sees the new value
fn a5() {
    println!("-- A5");
    let mut v = s(1);
    let base = &raw mut v;
    unsafe {
        let px = &raw mut (*base).x;
        let pb1 = &raw mut (*base).inner.b[1];
        let pa = &raw mut (*base).inner.a;
        println!("before {} {} {}", *px, *pb1, *pa);
        base.write(s(7));
        println!("after whole write {} {} {}", *px, *pb1, *pa);
        *pb1 = 99;
        *px += 1;
        base.write(S { inner: Inner { a: 200, ..(*base).inner.clone() }, ..ptr::read(base) });
        println!("after second write {} {} {}", *px, *pb1, *pa);
    }
    println!("{:?}", v);
    // the same over a heap value and over an array element
    let mut bx = Box::new(s(2));
    let hb = &raw mut *bx;
    let mut arr = [s(3), s(4), s(5)];
    let ab = arr.as_mut_ptr();
    unsafe {
        let hz = &raw mut (*hb).z;
        let ay = &raw mut (*ab.add(1)).y;
        let ai = &raw mut (*ab.add(2)).inner.b[2];
        *hb = s(20);
        ab.add(1).write(s(40));
        *ab.add(2) = s(50);
        println!("heap z {} elem y {} elem b2 {}", *hz, *ay, *ai);
        *ay = 1;
        *ai = -1;
    }
    println!("{:?} {:?} {:?}", bx.z, arr[1].y, arr[2].inner.b);
}

// A6: a bitwise duplicate is a separate value: mutating the original leaves it alone, and the other way round
fn a6() {
    println!("-- A6");
    let mut orig = s(3);
    let mut dup: S = unsafe { ptr::read(&orig) };
    orig.x = 100;
    orig.inner.b[0] = 101;
    orig.inner.a = 102;
    println!("orig {:?}", orig);
    println!("dup  {:?}", dup);
    dup.inner.b[2] = 7;
    println!("orig b {:?} dup b {:?}", orig.inner.b, dup.inner.b);
    // of an array element, through a raw pointer, and of a nested field
    let mut v = vec![s(1), s(2)];
    let e: S = unsafe { ptr::read(v.as_ptr().add(1)) };
    let inner: Inner = unsafe { ptr::read(&raw const v[0].inner) };
    v[1].y = 0;
    v[0].inner.b[1] = 55;
    println!("e.y {} v[1].y {} inner {:?} v[0].inner {:?}", e.y, v[1].y, inner, v[0].inner);
    // mem::transmute_copy is a bitwise duplicate too
    let mut p = Point { x: 1, y: 2 };
    let q: Point = unsafe { mem::transmute_copy(&p) };
    p.x = 9;
    println!("{:?} {:?}", p, q);
}

// A7: a whole write through `r as *mut T` overwrites in place: every alias sees it
fn a7() {
    println!("-- A7");
    let mut v = s(1);
    let r = &mut v;
    let p = r as *mut S;
    let q = p;
    unsafe {
        *p = s(8);
        println!("through q {} {} {:?}", (*q).x, (*q).y, (*q).inner);
        (*q).inner = Inner { a: 1, b: [1, 2, 3] };
        println!("through p {:?}", (*p).inner);
        *q = S { x: -5, ..(*p).clone() };
    }
    println!("through r {:?}", r);
    println!("v {:?}", v);
    let mut vs = vec![Point { x: 0, y: 0 }; 4];
    let base = vs.as_mut_ptr();
    let mid = base.wrapping_add(3).wrapping_sub(1);
    unsafe {
        *base.add(2) = Point { x: 3, y: 4 };
        println!("via mid {:?}", *mid);
        *mid = Point { x: 5, y: 6 };
        println!("via base {:?}", *base.add(2));
        base.add(3).write(*mid);
    }
    println!("{:?}", vs);
    // into a box and into a field of a box
    let mut b = Box::new(s(2));
    let bp = &mut *b as *mut S;
    let ip = unsafe { &raw mut (*bp).inner };
    unsafe {
        *ip = Inner { a: 9, b: [9, 9, 9] };
        *bp = S { y: 77, ..(*bp).clone() };
    }
    println!("{:?}", b);
}

// A10: container_of: from a raw field pointer back to the struct that holds it
#[repr(C)]
struct Node { id: u32, link: Link, val: i64 }
#[repr(C)]
struct Link { next: *mut Link, prev: *mut Link }
unsafe fn node_of(l: *mut Link) -> *mut Node { unsafe { l.byte_sub(offset_of!(Node, link)).cast::<Node>() } }
fn a10() {
    println!("-- A10");
    let mut v = s(4);
    let base = &raw mut v;
    unsafe {
        let pz = &raw mut (*base).z;
        let back = pz.cast::<u8>().sub(offset_of!(S, z)).cast::<S>();
        println!("from z: x {} y {} z {}", (*back).x, (*back).y, (*back).z);
        let pb = &raw mut (*base).inner.b[2];
        let inner = pb.cast::<u8>().sub(offset_of!(Inner, b) + 2 * 4).cast::<Inner>();
        let outer = inner.byte_sub(offset_of!(S, inner)).cast::<S>();
        (*outer).x = 44;
        (*inner).a = 45;
        println!("from b[2]: {:?}", *outer);
    }
    // a little intrusive ring of three nodes in a Vec, walked through links only
    let mut nodes: Vec<Node> = (0..3).map(|i| Node { id: i, link: Link { next: ptr::null_mut(), prev: ptr::null_mut() }, val: i as i64 * -10 }).collect();
    let b = nodes.as_mut_ptr();
    unsafe {
        for i in 0..3 {
            (*b.add(i)).link.next = &raw mut (*b.add((i + 1) % 3)).link;
            (*b.add(i)).link.prev = &raw mut (*b.add((i + 2) % 3)).link;
        }
        let mut l = &raw mut (*b).link;
        for _ in 0..4 {
            let n = node_of(l);
            (*n).val += 1;
            print!("{}:{} ", (*n).id, (*n).val);
            l = (*l).next;
        }
        let n = node_of((*l).prev);
        println!("prev of {} is {}", (*node_of(l)).id, (*n).id);
    }
    println!("{:?}", nodes.iter().map(|n| n.val).collect::<Vec<_>>());
}

// A12: an element's address equals the base address plus index times size
fn a12() {
    println!("-- A12");
    let v = vec![s(1), s(2), s(3), s(4)];
    let base = v.as_ptr() as usize;
    for i in 0..v.len() {
        let a = &v[i] as *const S as usize;
        let b = unsafe { v.as_ptr().add(i) } as usize;
        print!("{} {} {}; ", a == b, a - base, (a - base) / mem::size_of::<S>());
    }
    println!();
    let s0 = &v[0];
    let fy = &s0.y as *const u64 as usize - s0 as *const S as usize;
    let fb = &s0.inner.b[1] as *const i32 as usize - s0 as *const S as usize;
    println!("field offsets {} {} (offset_of {} {})", fy == offset_of!(S, y), fb, offset_of!(S, y) == fy, offset_of!(S, inner) + offset_of!(Inner, b) + 4);
    let arr = [[1u16; 3]; 4];
    let a21 = &arr[2][1] as *const u16 as usize - &arr as *const _ as usize;
    let flat = unsafe { (&raw const arr).cast::<u16>().add(7) } as usize - &arr as *const _ as usize;
    println!("nested {} {}", a21, flat);
    let sl = &v[1..3];
    println!("subslice {} {}", sl.as_ptr() as usize - base, sl.as_ptr_range().end as usize - base);
    let pts = [Point { x: 1, y: 2 }, Point { x: 3, y: 4 }];
    let py = &pts[1].y as *const i32 as usize - pts.as_ptr() as usize;
    println!("point y {}", py);
}

// A13: one UnsafeCell (or Cell) aggregate seen through two aliases: a write through one shows through the other
fn a13() {
    println!("-- A13");
    let c = UnsafeCell::new(s(5));
    let (r1, r2) = (&c, &c);
    unsafe {
        *r1.get() = s(6);
        println!("r2 sees {} {:?}", (*r2.get()).x, (*r2.get()).inner);
        (*r2.get()).inner.b[0] = 600;
        let p = r1.get();
        (*p).y += 1;
        println!("r1 sees {:?}", *r1.get());
    }
    let pc = Cell::new(Point { x: 1, y: 1 });
    let (a, b) = (&pc, &pc);
    a.set(Point { x: 2, y: 3 });
    println!("b {:?}", b.get());
    b.set(Point { x: b.get().y, y: a.get().x });
    println!("a {:?}", a.get());
    let old = a.replace(Point { x: 0, y: 0 });
    println!("old {:?} now {:?}", old, b.get());
    // cells inside a struct shared by two references, and a slice of cells
    struct Pair { l: Cell<Point>, r: UnsafeCell<[i32; 4]> }
    let pr = Pair { l: Cell::new(Point { x: 7, y: 8 }), r: UnsafeCell::new([0; 4]) };
    let (p1, p2) = (&pr, &pr);
    p1.l.set(Point { x: 70, ..p2.l.get() });
    unsafe { (*p1.r.get())[2] = 5; (*p2.r.get())[3] = (*p1.r.get())[2] * 2; }
    println!("{:?} {:?}", p2.l.get(), unsafe { *p1.r.get() });
    let mut arr = [Point { x: 0, y: 0 }; 3];
    let cells: &[Cell<Point>] = Cell::from_mut(&mut arr[..]).as_slice_of_cells();
    let (c0, c2) = (&cells[0], &cells[2]);
    c0.set(Point { x: 1, y: 2 });
    c2.set(c0.get());
    cells[1].swap(c0);
    println!("{:?}", arr);
}

// A15: reuse a Vec<T> buffer as a Vec<U> of the same alignment
fn a15() {
    println!("-- A15");
    let pts: Vec<Point> = (0..5).map(|i| Point { x: i, y: i * 10 }).collect();
    let mut pts = ManuallyDrop::new(pts);
    let (p, len, cap) = (pts.as_mut_ptr(), pts.len(), pts.capacity());
    let mut pairs: Vec<[i32; 2]> = unsafe { Vec::from_raw_parts(p.cast::<[i32; 2]>(), len, cap) };
    println!("{:?}", pairs);
    pairs[1][0] = -1;
    pairs.swap(0, 4);
    pairs.push([100, 200]);
    println!("{:?}", pairs);
    // u32 -> f32 bits, then back
    let words: Vec<u32> = vec![0x3f80_0000, 0x4049_0fdb, 0xc000_0000, 0x7f80_0000];
    let mut words = ManuallyDrop::new(words);
    let mut floats: Vec<f32> = unsafe { Vec::from_raw_parts(words.as_mut_ptr().cast(), words.len(), words.capacity()) };
    println!("{:?}", floats);
    floats[0] *= 3.0;
    floats.retain(|f| f.is_finite());
    let mut floats = ManuallyDrop::new(floats);
    let back: Vec<u32> = unsafe { Vec::from_raw_parts(floats.as_mut_ptr().cast(), floats.len(), floats.capacity()) };
    println!("{:x?}", back);
    // [u8; 4] -> u8 with four times the length (alignment 1 both)
    let quads: Vec<[u8; 4]> = vec![[1, 2, 3, 4], [5, 6, 7, 8], [250, 251, 252, 253]];
    let mut quads = ManuallyDrop::new(quads);
    let mut bytes: Vec<u8> = unsafe { Vec::from_raw_parts(quads.as_mut_ptr().cast(), quads.len() * 4, quads.capacity() * 4) };
    bytes.reverse();
    bytes.extend_from_slice(&[9, 9]);
    println!("{:?} len {}", bytes, bytes.len());
    // emptied and refilled with another type: the same allocation, new contents
    let mut v: Vec<Point> = vec![Point { x: 1, y: 1 }; 3];
    v.clear();
    let mut v = ManuallyDrop::new(v);
    let mut w: Vec<(u32, i32)> = unsafe { Vec::from_raw_parts(v.as_mut_ptr().cast(), 0, v.capacity()) };
    w.push((7, -7));
    w.push((8, -8));
    w[0].1 *= 3;
    println!("{:?}", w);
    let mut w = ManuallyDrop::new(w);
    let mut pts2: Vec<Point> = unsafe { Vec::from_raw_parts(w.as_mut_ptr().cast(), w.len(), w.capacity()) };
    pts2.push(Point { x: 42, y: 43 });
    println!("{:?}", pts2);
}

// A16: a byte-wise copy of a struct holding pointers moves the pointers, not just their bits
struct Holder<'a> { r: &'a i32, b: Box<[u16; 3]>, s: String, n: u32, p: *const u8 }
fn a16() {
    println!("-- A16");
    let target = 31;
    let text = String::from("pointer target");
    let src = Holder { r: &target, b: Box::new([1, 2, 3]), s: "héllo".to_string(), n: 0xdead_beef, p: text.as_ptr() };
    let src = ManuallyDrop::new(src);
    let mut dst = MaybeUninit::<Holder>::uninit();
    unsafe { ptr::copy_nonoverlapping((&raw const *src).cast::<u8>(), dst.as_mut_ptr().cast::<u8>(), mem::size_of::<Holder>()) };
    let mut d = unsafe { dst.assume_init() };
    println!("{} {:?} {} {:#x} {}", d.r, d.b, d.s, d.n, unsafe { *d.p.add(8) } as char);
    d.b[1] = 20;
    d.s.push_str(" world");
    println!("{:?} {}", d.b, d.s);
    // byte by byte, as MaybeUninit<u8>, which keeps each pointer's bytes together
    let mut dst2 = MaybeUninit::<Holder>::uninit();
    let (from, to) = ((&raw const d).cast::<MaybeUninit<u8>>(), dst2.as_mut_ptr().cast::<MaybeUninit<u8>>());
    for i in 0..mem::size_of::<Holder>() { unsafe { *to.add(i) = *from.add(i) } }
    mem::forget(d);
    let mut e = unsafe { dst2.assume_init() };
    e.n += 1;
    println!("{} {:?} {} {:#x} {}", e.r, e.b, e.s, e.n, unsafe { *e.p } as char);
    // a slice of pointer-holding values copied as bytes into a fresh buffer
    let vals = [Box::new(1u8), Box::new(2), Box::new(3)];
    let vals = ManuallyDrop::new(vals);
    let mut out: [MaybeUninit<Box<u8>>; 3] = [const { MaybeUninit::uninit() }; 3];
    unsafe { ptr::copy_nonoverlapping((&raw const *vals).cast::<u8>(), out.as_mut_ptr().cast::<u8>(), mem::size_of::<[Box<u8>; 3]>()) };
    let out: [Box<u8>; 3] = unsafe { mem::transmute(out) };
    println!("{:?}", out);
}

// A17: tagged pointers with map_addr: the low bits carry a tag and the pointer still works once cleared
fn a17() {
    println!("-- A17");
    let raw: Vec<*mut S> = (0..4).map(|i| Box::into_raw(Box::new(s(i)))).collect();
    let tagged: Vec<*mut S> = raw.iter().enumerate().map(|(i, p)| p.map_addr(|a| a | (i & 3))).collect();
    for t in &tagged {
        let tag = t.addr() & 3;
        let p = t.map_addr(|a| a & !3);
        unsafe {
            (*p).x += 10 * tag as i32;
            print!("tag {} x {} y {}; ", tag, (*p).x, (*p).y);
        }
    }
    println!();
    for p in raw { drop(unsafe { Box::from_raw(p) }) }
    // byte offsets into a struct, then back with wrapping arithmetic
    let mut v = s(9);
    let base = (&raw mut v).cast::<u8>();
    let to_z = base.wrapping_add(offset_of!(S, z)).cast::<f32>();
    unsafe { *to_z = 2.5 };
    let away = base.wrapping_add(1000).wrapping_sub(1000 - offset_of!(S, x)).cast::<i32>();
    unsafe { *away = -9 };
    println!("{} {}", v.z, v.x);
    let b = Box::new(0x1234_5678u32);
    let p = Box::into_raw(b);
    let t = p.map_addr(|a| a | 2);
    println!("{} {:#x}", t.addr() % 4, unsafe { *t.map_addr(|a| a & !3) });
    drop(unsafe { Box::from_raw(t.with_addr(t.addr() - 2)) });
}

// A18: moving out of a field and reassigning it must not leave the moved value aliased with the new one
struct Outer { p: Point2, name: String, list: Vec<Point2> }
#[derive(Debug)]
struct Point2 { x: i32, y: i32 }
fn a18() {
    println!("-- A18");
    let mut o = Outer { p: Point2 { x: 1, y: 2 }, name: "first".into(), list: vec![Point2 { x: 3, y: 4 }] };
    let mut taken = o.p;
    o.p = Point2 { x: 10, y: 20 };
    taken.x = -1;
    println!("taken {:?} o.p {:?}", taken, o.p);
    o.p.y = 99;
    println!("taken {:?} o.p {:?}", taken, o.p);
    let name = o.name;
    o.name = String::from("second");
    o.name.push('!');
    println!("{} {}", name, o.name);
    let mut l = o.list;
    o.list = Vec::new();
    o.list.push(Point2 { x: 5, y: 6 });
    l[0].x = 30;
    println!("{:?} {:?}", l, o.list);
    // in a loop, the moved value kept in a Vec while the field is refilled
    let mut kept = Vec::new();
    for i in 0..3 {
        let t = o.p;
        kept.push(t);
        o.p = Point2 { x: i, y: i * i };
        kept.last_mut().unwrap().y += 1000;
    }
    println!("{:?} {:?}", kept, o.p);
    // only on one branch
    let mut q = Outer { p: Point2 { x: 7, y: 7 }, name: String::new(), list: vec![] };
    let mut out = None;
    for i in 0..2 {
        if i == 0 { out = Some(q.p); q.p = Point2 { x: 8, y: 8 }; } else { q.p.x += 1; }
    }
    if let Some(p) = &mut out { p.y = 0 }
    println!("{:?} {:?}", out, q.p);
}

// A19: unaligned word reads and writes over bytes
fn a19() {
    println!("-- A19");
    let mut bytes: [u8; 16] = std::array::from_fn(|i| (i as u8).wrapping_mul(37).wrapping_add(1));
    println!("{:?}", bytes);
    let p = bytes.as_ptr();
    unsafe {
        for off in 0..5 {
            let w32 = p.add(off).cast::<u32>().read_unaligned();
            let w16 = p.add(off).cast::<u16>().read_unaligned();
            let w64 = p.add(off).cast::<u64>().read_unaligned();
            println!("off {} u16 {:#06x} u32 {:#010x} u64 {:#018x} i32 {}", off, w16, w32, w64, p.add(off).cast::<i32>().read_unaligned());
        }
        let q = bytes.as_mut_ptr();
        q.add(3).cast::<u32>().write_unaligned(0xa1b2_c3d4);
        q.add(7).cast::<u64>().write_unaligned(u64::MAX - 1);
        q.add(1).cast::<f32>().write_unaligned(-1.5);
    }
    println!("{:?}", bytes);
    let f = unsafe { bytes.as_ptr().add(1).cast::<f32>().read_unaligned() };
    println!("{} {}", f, u32::from_le_bytes(bytes[3..7].try_into().unwrap()));
    #[repr(C, packed)]
    struct Packed { a: u8, b: u32, c: u16, d: u64 }
    let mut pk = Packed { a: 1, b: 0x0102_0304, c: 0xbeef, d: 0x1122_3344_5566_7788 };
    let b = unsafe { (&raw const pk.b).read_unaligned() };
    unsafe { (&raw mut pk.d).write_unaligned(b as u64 * 3) };
    let raw: [u8; 15] = unsafe { mem::transmute_copy(&pk) };
    let (c, d) = (pk.c, pk.d);
    println!("{:#x} {:#x} {:#x} {:?}", b, c, d, raw);
}

// A20: rewriting an enum through a raw pointer keeps it the same place: aliases see the new variant
#[derive(Debug, Clone)]
enum E { A(i32), B { x: u64, s: String }, C(Point), D }
fn show(e: &E) -> String { match e { E::A(n) => format!("A{n}"), E::B { x, s } => format!("B{x}{s}"), E::C(p) => format!("C{},{}", p.x, p.y), E::D => "D".into() } }
fn a20() {
    println!("-- A20");
    let mut e = E::A(1);
    let r = &mut e;
    let p = r as *mut E;
    let q = p;
    unsafe {
        *p = E::B { x: 5, s: "five".into() };
        println!("q sees {}", show(&*q));
        *q = E::C(Point { x: 1, y: 2 });
        println!("p sees {}", show(&*p));
        if let E::C(pt) = &mut *p { pt.y = 20 }
        println!("q sees {}", show(&*q));
        *q = E::D;
    }
    println!("r sees {}", show(r));
    *r = E::A(9);
    println!("e {}", show(&e));
    let mut v = vec![E::A(0), E::D, E::C(Point { x: 0, y: 0 })];
    let b = v.as_mut_ptr();
    unsafe {
        for i in 0..3 {
            let next = match &*b.add(i) {
                E::A(n) => E::C(Point { x: *n + 1, y: i as i32 }),
                E::D => E::B { x: i as u64, s: "d".repeat(i + 1) },
                E::C(pt) => E::A(pt.x - 5),
                E::B { .. } => E::D,
            };
            *b.add(i) = next;
        }
        let pay = match &mut *b.add(1) { E::B { s, .. } => s as *mut String, _ => ptr::null_mut() };
        (*pay).push('!');
    }
    println!("{:?}", v.iter().map(show).collect::<Vec<_>>());
    let mut o: Option<E> = Some(E::A(3));
    let op = &raw mut o;
    unsafe {
        *op = None;
        println!("{:?}", (*op).as_ref().map(show));
        *op = Some(E::B { x: 1, s: "x".into() });
    }
    println!("{:?}", o.as_ref().map(show));
}

fn main() {
    a5(); a6(); a7(); a10(); a12(); a13(); a15(); a16(); a17(); a18(); a19(); a20();
}
