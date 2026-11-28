// Unions of numbers used to reinterpret bits (ppv-lite86's vec128_storage, under rand's ChaCha).
#[derive(Clone, Copy)]
union V128 { u32x4: [u32; 4], u64x2: [u64; 2], u16x8: [u16; 8] }
union Word { u: u32, f: f32, b: [u8; 4] }
fn main() {
    let v = V128 { u32x4: [1, 2, 0xffff_ffff, 4] };
    unsafe {
        println!("{:x?} {:?}", v.u64x2, v.u16x8);
        let mut w = v;
        w.u64x2[1] = u64::MAX;
        println!("{:?} {:?}", w.u32x4, v.u32x4);
        w.u16x8[0] += 1;
        println!("{:?}", w.u32x4);
    }
    let mut x = Word { f: 1.5 };
    unsafe {
        println!("{:#x} {:?}", x.u, x.b);
        x.b[3] = 0xc0;
        println!("{} {:#x}", x.f, x.u);
        x.u = 0x4049_0fdb;
        println!("{}", x.f);
    }
    let arr = [V128 { u64x2: [7, 8] }, V128 { u16x8: [1; 8] }];
    println!("{:?}", arr.iter().map(|a| unsafe { a.u32x4[0] }).collect::<Vec<_>>());
}
