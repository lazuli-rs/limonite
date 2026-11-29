// A field's address against its struct's (docs/ADDRESSES.md): natively the field's offset in rustc's layout, for a
// struct that is a local, an element of an array, a field of another struct, or behind a Box; and back from a field's
// pointer to its struct.
use std::mem::offset_of;
struct S { a: u32, b: u64, c: (u8, u8), d: String }
struct Outer { x: u8, s: S, y: u32 }
fn offs(s: &S) -> [usize; 5] {
    let base = s as *const S as usize;
    [&s.a as *const u32 as usize - base, &s.b as *const u64 as usize - base, &s.c as *const (u8, u8) as usize - base, &s.c.1 as *const u8 as usize - base, &s.d as *const String as usize - base]
}
fn s(n: u32) -> S { S { a: n, b: n as u64 * 10, c: (n as u8, n as u8 + 1), d: format!("s{n}") } }
fn main() {
    let local = s(1);
    println!("local {:?}", offs(&local));
    println!("offset_of {:?}", [offset_of!(S, a), offset_of!(S, b), offset_of!(S, c), offset_of!(S, d)]);
    let v = vec![s(2), s(3), s(4)];
    println!("element {:?}", offs(&v[1]));
    let base = v.as_ptr() as usize;
    println!("element field {} {}", (&v[2].b as *const u64 as usize - base) / std::mem::size_of::<S>(), (&v[2].b as *const u64 as usize - base) % std::mem::size_of::<S>());
    let o = Outer { x: 1, s: s(5), y: 2 };
    let ob = &o as *const Outer as usize;
    println!("nested {} {} {} {:?}", &o.x as *const u8 as usize - ob, &o.s as *const S as usize - ob, &o.y as *const u32 as usize - ob, offs(&o.s));
    println!("nested field {}", &o.s.b as *const u64 as usize - ob);
    let bx = Box::new(s(6));
    println!("boxed {:?}", offs(&bx));
    // back from a field to its struct (container_of)
    let pb: *const u64 = &v[1].b;
    let back = unsafe { &*((pb as *const u8).sub(offset_of!(S, b)) as *const S) };
    println!("container_of {} {}", back.a, back.d);
    println!("{} {} {}", local.d, o.x as u32 + o.y + o.s.a, bx.c.0);
}
