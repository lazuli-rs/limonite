// T02 (docs/TORTURE.md): `&mut` to a field of a struct in a slice (direct and aggregate fields, nested), written, read back through the slice, then elements and fields swapped by every route (slice::swap, mem::swap, split_at_mut, ptr::swap, reverse, rotate, sort), with raw field pointers kept across the swaps
use std::mem;
use std::ptr;

#[derive(Debug, Clone, Copy, PartialEq)]
struct P {
    x: i32,
    y: f64,
    tag: u8,
}

#[derive(Debug, Clone, PartialEq)]
struct Rec {
    id: u32,
    pos: P,
    name: String,
    hits: u64,
    pair: (u8, [u16; 2]),
}

fn rec(i: u32) -> Rec {
    Rec {
        id: i,
        pos: P { x: i as i32 * 10, y: i as f64 + 0.25, tag: b'a' + i as u8 },
        name: format!("r{i}"),
        hits: (i as u64) << 40,
        pair: (i as u8, [i as u16 * 100, i as u16 * 1000]),
    }
}

fn dump(label: &str, s: &[Rec]) {
    println!("{label}:");
    for r in s {
        println!("  {} {:?} {} {:#x} {:?}", r.id, r.pos, r.name, r.hits, r.pair);
    }
}

#[inline(never)]
fn bump(r: &mut i32, by: i32) {
    *r += by;
}
#[inline(never)]
fn bump64(r: &mut u64) {
    *r = r.wrapping_mul(3).wrapping_add(1);
}
#[inline(never)]
fn pos_of(s: &mut [Rec], i: usize) -> &mut P {
    &mut s[i].pos
}
#[inline(never)]
fn field<'a>(p: &'a mut P) -> &'a mut f64 {
    &mut p.y
}

fn array_of_points() {
    println!("-- [P; 4]");
    let mut a = [P { x: 1, y: 1.5, tag: 1 }, P { x: 2, y: 2.5, tag: 2 }, P { x: 3, y: 3.5, tag: 3 }, P { x: 4, y: 4.5, tag: 4 }];
    {
        let r = &mut a[1].x;
        *r += 10;
        *r *= 2;
    }
    println!("a[1] = {:?}", a[1]);
    let ry = &mut a[2].y;
    *ry = -*ry;
    let rt = &mut a[3].tag;
    *rt = rt.wrapping_sub(5);
    println!("{:?}", a);
    bump(&mut a[0].x, 100);
    println!("a[0].x = {}", a[0].x);
    // two field refs into two elements at once
    let (l, r) = a.split_at_mut(2);
    let (fx, fy) = (&mut l[1].x, &mut r[0].y);
    mem::swap(fx, &mut (*fy as i32));
    *fy += 0.125;
    println!("after split: {:?}", a);
    a.swap(0, 3);
    println!("swapped 0,3: {:?}", a);
    let r0 = &mut a[0];
    r0.x = 7;
    println!("a[0] {:?} a[3] {:?}", a[0], a[3]);
    a[3].y = 0.0;
    println!("a[0] {:?} a[3] {:?}", a[0], a[3]);
    // swap whole elements through mem::swap of element refs
    let (l, r) = a.split_at_mut(1);
    mem::swap(&mut l[0], &mut r[2]);
    l[0].tag = 200;
    println!("after mem::swap: {:?}", a);
    // swap a field of one element with the same field of another
    let (l, r) = a.split_at_mut(2);
    mem::swap(&mut l[0].x, &mut r[1].x);
    mem::swap(&mut l[1].y, &mut r[0].y);
    println!("fields swapped: {:?}", a);
    // a copy taken before the swap does not follow it
    let before = a[1];
    a.swap(1, 2);
    a[2].x += 1;
    println!("copy {:?} now a[1] {:?} a[2] {:?}", before, a[1], a[2]);
}

fn records() {
    println!("-- Vec<Rec>");
    let mut v: Vec<Rec> = (0..5).map(rec).collect();
    {
        let s = v.as_mut_slice();
        let h = &mut s[1].hits;
        *h += 1;
        bump64(&mut s[2].hits);
        let n = &mut s[3].name;
        n.push_str("-renamed");
        let px = &mut s[4].pos.x;
        *px = -*px;
        let inner = &mut s[0].pair.1[1];
        *inner = inner.wrapping_add(65000);
        let t = &mut s[2].pair.0;
        *t ^= 0xff;
    }
    dump("written", &v);
    {
        let p = pos_of(&mut v, 2);
        p.tag = b'Z';
        let y = field(p);
        *y = y.powi(2);
    }
    let p3 = pos_of(&mut v, 3);
    *p3 = P { x: 333, y: 3.33, tag: b'3' };
    println!("v[2].pos {:?} v[3].pos {:?}", v[2].pos, v[3].pos);
    for r in v.iter_mut() {
        let h = &mut r.hits;
        *h = h.rotate_right(8);
        bump(&mut r.pos.x, r.id as i32);
    }
    dump("iter_mut", &v);
    v.swap(0, 4);
    v[0].pos.x = 4000;
    v[4].name.push('!');
    dump("swap 0,4", &v);
    {
        let (l, r) = v.split_at_mut(2);
        mem::swap(&mut l[1].pos, &mut r[0].pos);
        mem::swap(&mut l[0].name, &mut r[2].name);
        mem::swap(&mut l[0].pair, &mut r[1].pair);
        l[1].pos.y = 11.0;
        r[0].pos.y = 22.0;
    }
    dump("field swaps", &v);
    // swap an element field with a local
    let mut local = P { x: -1, y: -1.0, tag: b'L' };
    mem::swap(&mut v[1].pos, &mut local);
    local.x = -2;
    v[1].pos.x += 1;
    println!("local {:?} v[1].pos {:?}", local, v[1].pos);
    let old = mem::replace(&mut v[2].pos, local);
    v[2].pos.tag = b'R';
    println!("old {:?} v[2].pos {:?} local {:?}", old, v[2].pos, local);
    v.reverse();
    v[0].hits = 1;
    dump("reversed", &v);
    v.rotate_left(2);
    v[0].id += 100;
    dump("rotated", &v);
    v.sort_by_key(|r| r.pos.x);
    for (i, r) in v.iter_mut().enumerate() {
        r.id = i as u32;
    }
    dump("sorted by pos.x", &v);
    let ids: Vec<u32> = v.iter().map(|r| r.id).collect();
    let names: Vec<&str> = v.iter().map(|r| r.name.as_str()).collect();
    println!("{ids:?} {names:?}");
}

fn raw_pointers() {
    println!("-- raw field pointers across swaps");
    let mut a = [P { x: 10, y: 0.5, tag: 0 }, P { x: 20, y: 1.5, tag: 1 }, P { x: 30, y: 2.5, tag: 2 }, P { x: 40, y: 3.5, tag: 3 }];
    let base = a.as_mut_ptr();
    unsafe {
        let px0 = &raw mut (*base).x;
        let py2 = &raw mut (*base.add(2)).y;
        let pe3 = base.add(3);
        *px0 += 1;
        *py2 *= 2.0;
        println!("{:?}", &*ptr::slice_from_raw_parts(base, 4));
        // the pointers name places, not values: after a swap they see the new contents
        ptr::swap(base, base.add(3));
        println!("after ptr::swap: *px0 = {} (*pe3).x = {}", *px0, (*pe3).x);
        *px0 = 99;
        (*pe3).tag = 33;
        println!("{:?}", &*ptr::slice_from_raw_parts(base, 4));
        let s = std::slice::from_raw_parts_mut(base, 4);
        s.swap(2, 1);
        println!("after slice swap: *py2 = {}", *py2);
        *py2 = -1.0;
        let s = std::slice::from_raw_parts_mut(base, 4);
        s.reverse();
        println!("after reverse: *px0 = {} *py2 = {} (*pe3).x = {}", *px0, *py2, (*pe3).x);
        let s = std::slice::from_raw_parts_mut(base, 4);
        s.rotate_right(1);
        *px0 += 1000;
        println!("after rotate: {:?}", &*ptr::slice_from_raw_parts(base, 4));
        ptr::swap_nonoverlapping(base, base.add(2), 2);
        println!("after swap_nonoverlapping: *px0 = {} *py2 = {}", *px0, *py2);
        let tmp = ptr::read(pe3);
        ptr::copy(base, base.add(1), 3);
        ptr::write(base, tmp);
        println!("after shift: {:?}", &*ptr::slice_from_raw_parts(base, 4));
    }
    println!("final {:?}", a);
}

fn tuples() {
    println!("-- [(u8, [u16; 2], P); 3]");
    let mut t = [(1u8, [10u16, 11], P { x: 1, y: 0.1, tag: 9 }), (2, [20, 21], P { x: 2, y: 0.2, tag: 8 }), (3, [30, 31], P { x: 3, y: 0.3, tag: 7 })];
    let r = &mut t[1].1[1];
    *r = 999;
    let q = &mut t[2].2.tag;
    *q += 1;
    let z = &mut t[0].0;
    *z = 255;
    println!("{:?}", t);
    t.swap(0, 2);
    let r = &mut t[0].1;
    r.swap(0, 1);
    let rr = &mut t[2].2;
    rr.y = rr.y * 100.0;
    println!("{:?}", t);
    let [a, b, c] = &mut t;
    mem::swap(&mut a.2, &mut c.2);
    mem::swap(&mut b.1, &mut c.1);
    a.2.x = -1;
    println!("{:?}", t);
}

fn main() {
    array_of_points();
    records();
    raw_pointers();
    tuples();
}
