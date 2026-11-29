// T08 (docs/TORTURE.md): a `union` of f64, u64, i64, [u8; 8], [u16; 4], [u32; 2] and a two-word struct, written through one field and read through the others (also through references to fields, in arrays and in a struct); f64/f32 to_bits/from_bits round trips at every edge, NaN payloads included; a u128 union
use std::mem;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Halves {
    lo: u32,
    hi: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
union U {
    f: f64,
    u: u64,
    i: i64,
    b: [u8; 8],
    h: [u16; 4],
    w: [u32; 2],
    s: Halves,
}

#[repr(C)]
#[derive(Clone, Copy)]
union U32 {
    f: f32,
    u: u32,
    b: [u8; 4],
    i: i32,
}

#[repr(C)]
union Wide {
    x: u128,
    q: [u64; 2],
    d: [f64; 2],
    b: [u8; 16],
    n: i128,
}

#[derive(Clone, Copy)]
struct Tagged {
    tag: u8,
    val: U,
}

fn show(label: &str, u: U) {
    unsafe {
        println!("{label}: f {:?} u {:#018x} i {} b {:02x?} h {:04x?} w {:08x?} s {:x?}", u.f, u.u, u.i, u.b, u.h, u.w, u.s);
    }
}

fn punning() {
    println!("-- punning");
    for f in [0.0, -0.0, 1.0, -1.5, 0.1, 1e300, f64::MIN_POSITIVE, 5e-324, f64::MAX, f64::INFINITY, f64::NEG_INFINITY] {
        show(&format!("{f:e}"), U { f });
    }
    show("u", U { u: 0x0123_4567_89ab_cdef });
    show("u max", U { u: u64::MAX });
    show("i min", U { i: i64::MIN });
    show("i -2", U { i: -2 });
    show("bytes", U { b: [0, 0, 0, 0, 0, 0, 0xf0, 0x3f] });
    show("halves", U { s: Halves { lo: 0, hi: 0x4000_0000 } });
    show("words", U { w: [0xffff_ffff, 0x7fef_ffff] });
    show("u16s", U { h: [1, 2, 3, 0x8000] });
}

fn partial_writes() {
    println!("-- partial writes");
    let mut u = U { f: 1.0 };
    unsafe {
        u.b[7] ^= 0x80;
        println!("sign flipped: {}", u.f);
        u.h[3] = 0x4059;
        println!("exponent set: {}", u.f);
        u.w[0] = 0x8000_0000;
        println!("low word: {} {:#x}", u.f, u.u);
        let r = &mut u.s;
        r.hi = 0xbff0_0000;
        r.lo = 0;
        println!("via &mut Halves: {}", u.f);
        let rb = &mut u.b;
        rb.reverse();
        println!("bytes reversed: {:#018x}", u.u);
        u.u = u.u.rotate_left(16);
        let rf = &mut u.f;
        *rf = -*rf;
        println!("negated: {:#018x} {}", u.u, u.i);
        let ri = &mut u.i;
        *ri = ri.wrapping_add(1);
        println!("i + 1: {:02x?}", u.b);
        let pb = &raw mut u.b;
        (*pb)[0] = 0xff;
        (*pb)[1] = 0xff;
        println!("raw bytes: {:#x} {:04x?}", u.u, u.h);
    }
}

fn round_trips() {
    println!("-- f64 to_bits/from_bits");
    let vals = [0.0f64, -0.0, 1.0, -1.0, 0.5, f64::MIN_POSITIVE, f64::from_bits(1), f64::MAX, f64::MIN, f64::EPSILON, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 1.0 / 3.0, std::f64::consts::PI];
    for v in vals {
        let b = v.to_bits();
        let back = f64::from_bits(b);
        let u = U { u: b };
        println!("{v:?} bits {b:#018x} back {back:?} same {} union {:?} eq {}", back.to_bits() == b, unsafe { u.f }, unsafe { u.f.to_bits() } == b);
    }
    println!("-- NaN payloads");
    for bits in [0x7ff8_0000_0000_0000u64, 0xfff8_0000_0000_0000, 0x7ff8_0000_0000_0001, 0x7fff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff, 0x7ff0_0000_0000_0001, 0x7ff4_0000_dead_beef, 0xfff0_0000_0000_0002] {
        let f = f64::from_bits(bits);
        let u = U { f };
        let mut arr = [0.0f64; 2];
        arr[1] = f;
        let b2 = arr[1].to_bits();
        let boxed = Box::new(f);
        let b3 = boxed.to_bits();
        let copy = U { u: unsafe { u.u } };
        println!("{bits:#018x}: nan {} sign {} to_bits {:#018x} union {:#018x} array {:#018x} box {:#018x} copy {:#018x}", f.is_nan(), f.is_sign_negative(), f.to_bits(), unsafe { u.u }, b2, b3, unsafe { copy.f.to_bits() });
    }
    println!("-- f32");
    let vals = [0.0f32, -0.0, 1.0, 0.1, f32::MIN_POSITIVE, 1e-45, f32::MAX, f32::INFINITY, -f32::INFINITY, f32::NAN, 16777217.0];
    for v in vals {
        let u = U32 { f: v };
        unsafe {
            println!("{v:?} bits {:#010x} i {} b {:02x?} back {:?}", u.u, u.i, u.b, f32::from_bits(u.u));
        }
    }
    for bits in [0x7fc0_0000u32, 0xffc0_0000, 0x7f80_0001, 0x7fbf_ffff, 0xff80_1234] {
        let f = f32::from_bits(bits);
        let u = U32 { f };
        let widened = f as f64;
        println!("{bits:#010x}: to_bits {:#010x} union {:#010x} nan {} widened nan {}", f.to_bits(), unsafe { u.u }, f.is_nan(), widened.is_nan());
    }
    // order through bits
    let mut v = vec![3.5f64, -0.0, 0.0, -7.25, f64::INFINITY, -f64::INFINITY, 1e-310, -1e-310];
    v.sort_by(|a, b| a.total_cmp(b));
    println!("total_cmp {:?}", v);
    let mut keys: Vec<i64> = v.iter().map(|f| { let i = f.to_bits() as i64; i ^ (((i >> 63) as u64) >> 1) as i64 }).collect();
    let sorted = keys.windows(2).all(|w| w[0] <= w[1]);
    keys.dedup();
    println!("keys sorted {sorted} distinct {}", keys.len());
}

fn in_containers() {
    println!("-- unions in arrays and structs");
    let mut arr = [U { u: 0 }; 4];
    arr[0].f = 2.5;
    arr[1].b = *b"limonite";
    arr[2].w = [1, 2];
    arr[3].i = -1;
    for (k, u) in arr.iter().enumerate() {
        show(&format!("arr[{k}]"), *u);
    }
    arr.swap(0, 1);
    unsafe {
        arr[2].h[0] = 0xabcd;
        println!("after swap: {:?} {:?}", std::str::from_utf8(&arr[0].b), arr[1].f);
        println!("arr[2] {:#x}", arr[2].u);
    }
    let mut t = Tagged { tag: 1, val: U { f: -0.0 } };
    unsafe {
        t.val.b[0] = 1;
        println!("tagged {} {:#x} {:e}", t.tag, t.val.u, t.val.f);
        let r = &mut t.val;
        r.w[1] = 0x3ff0_0000;
        r.w[0] = 0;
        println!("tagged {}", t.val.f);
    }
    let copy = t;
    t.val.u = 0;
    println!("copy kept {:?} original {:?}", unsafe { copy.val.f }, unsafe { t.val.f });
    let us: Vec<U> = (0..4).map(|i| U { f: i as f64 * 0.25 }).collect();
    let words: Vec<u64> = us.iter().map(|u| unsafe { u.u }).collect();
    println!("vec {:x?}", words);
    println!("sizes {} {} {} {}", mem::size_of::<U>(), mem::size_of::<U32>(), mem::size_of::<Wide>(), mem::size_of::<Tagged>());
}

fn wide() {
    println!("-- u128 union");
    let mut w = Wide { x: 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff };
    unsafe {
        println!("q {:x?} b {:02x?}", w.q, w.b);
        w.q[1] = u64::MAX;
        println!("x {:#x} n {}", w.x, w.n);
        w.d = [1.0, -2.0];
        println!("x {:#034x}", w.x);
        w.b[15] = 0x7f;
        w.b[0] = 0;
        println!("d {:?} n {}", w.d, w.n);
        w.n = i128::MIN + 1;
        println!("q {:x?} d1 {:?}", w.q, w.d[1]);
    }
}

fn main() {
    punning();
    partial_writes();
    round_trips();
    in_containers();
    wide();
}
