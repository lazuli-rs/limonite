// MaybeUninit of an empty array assumed initialized: an empty array (slab's get_disjoint_mut::<0>)
use std::mem::MaybeUninit;
fn none<'a, const N: usize>(v: &'a mut [i32]) -> [&'a mut i32; N] {
    let mut out: MaybeUninit<[&mut i32; N]> = MaybeUninit::uninit();
    let p = out.as_mut_ptr() as *mut &mut i32;
    for (i, x) in v.iter_mut().take(N).enumerate() { unsafe { p.add(i).write(x) } }
    unsafe { out.assume_init() }
}
fn main() {
    let mut v = vec![1, 2, 3];
    let e: [&mut i32; 0] = none(&mut v);
    println!("{}", e.len());
    let [a, b] = none::<2>(&mut v);
    *a += 10; *b += 20;
    println!("{v:?}");
}
