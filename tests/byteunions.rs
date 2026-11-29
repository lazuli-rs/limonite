// Byte unions (all members numbers or arrays of numbers): an array member written whole (it emitted an assignment to a
// `new` expression, a SyntaxError) and a u128 member built (no setter for it), found by the torture tests, T08
union W { x: u128, d: [f64; 2] }
union V { x: u128, q: [u64; 2], w: [u32; 4] }
fn main() {
    let mut w = W { x: 0 }; w.d = [1.0, -2.0]; println!("{:#x}", unsafe { w.x });
    unsafe { w.d[1] = 0.5; } println!("{:#x} {:?}", unsafe { w.x }, unsafe { w.d });
    let mut v = V { x: 1 << 64 | 2 }; println!("{:?} {:?}", unsafe { v.q }, unsafe { v.w });
    v.w = [9, 8, 7, 6]; println!("{:#x} {:?}", unsafe { v.x }, unsafe { v.q });
    let n = V { x: u128::MAX - 5 }; println!("{:x?}", unsafe { n.w });
}
