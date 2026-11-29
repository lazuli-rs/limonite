// Unions with struct members kept as their bytes (docs/FLATTEN.md): a struct member read whole, written whole and field by
// field, nested, through a reference, punned with numbers and byte arrays (found by the torture tests, T08: members
// were kept apart, so a member read was not the one written)
#[derive(Clone, Copy, Debug, PartialEq)] struct H { lo: u32, hi: u32 }
#[derive(Clone, Copy, Debug)] struct In { a: u8, b: H }
#[derive(Clone, Copy)] union U { f: f64, u: u64, s: H, b: [u8; 8] }
#[derive(Clone, Copy)] union V { w: [u32; 3], n: In }
#[inline(never)] fn show(u: U) { unsafe { println!("{:x} {:x} {:?} {:?}", u.u, u.s.hi, u.s, u.b) } }
fn main() {
    show(U { f: 1.0 });
    let mut u = U { s: H { lo: 1, hi: 2 } }; show(u);
    unsafe { u.s.hi = 0x3ff00000; u.s.lo = 0; } show(u); println!("{}", unsafe { u.f });
    let h: H = unsafe { u.s }; unsafe { u.u = 7; } println!("{:?} {:?}", h, unsafe { u.s });
    let p: &mut H = unsafe { &mut u.s }; p.lo += 1; println!("{}", unsafe { u.u });
    let mut v = V { w: [0x01020304, 5, 6] }; println!("{:?}", unsafe { v.n }); unsafe { v.n.b.hi = 9; } println!("{:?}", unsafe { v.w });
    println!("{}", unsafe { u.s } == H { lo: 8, hi: 0 });
}
