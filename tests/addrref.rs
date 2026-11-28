// The address of a reference to a plain value (kept as the value itself): compared, offset and cast. The references
// here are made by built-in indexing; one returned by a function (`Vec`'s `Index::index`) has no address yet.
#[inline(never)]
fn first_ptr(v: &[u8]) -> *const u8 { &v[0] as *const u8 }
fn main() {
    let v = vec![1u8, 2, 3, 4, 5];
    let s: &[u8] = &v;
    let p = &s[0] as *const u8;
    println!("{}", p == v.as_ptr());
    let q = &s[2] as *const u8;
    println!("{} {}", unsafe { q.offset_from(p) }, unsafe { *q });
    println!("{}", first_ptr(&v[1..]) == unsafe { v.as_ptr().add(1) });
    let words = [10u32, 20, 30];
    let r = &words[1];
    let rp: *const u32 = r;
    println!("{} {}", unsafe { *rp.add(1) }, rp == words.as_ptr().wrapping_add(1));
    let x = 7i64;
    let px = &x as *const i64;
    println!("{}", unsafe { *px });
    let bytes = &words[0] as *const u32 as *const u8;
    println!("{}", unsafe { *bytes.add(4) });
}
