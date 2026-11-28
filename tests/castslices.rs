// number slices seen as other number types through raw parts (bytemuck's cast_slice pattern): views, not copies
fn as_bytes_mut(v: &mut [u32]) -> &mut [u8] { unsafe { std::slice::from_raw_parts_mut(v.as_mut_ptr() as *mut u8, v.len() * 4) } }
fn as_u16(v: &[u64]) -> &[u16] { unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u16, v.len() * 4) } }
fn main() {
    let mut w = vec![0u32; 4];
    as_bytes_mut(&mut w)[5] = 1;
    as_bytes_mut(&mut w)[15] = 0x80;
    println!("{:x?}", w);
    let q = [0x0001_0002_0003_0004u64, u64::MAX];
    println!("{:?}", as_u16(&q));
    let mut a = [0u16; 8];
    let p = a.as_mut_ptr() as *mut u64;
    unsafe { *p.add(1) = 0x1111_2222_3333_4444 }
    println!("{:x?}", a);
    let mut f = [1.0f32, 2.0];
    let bits = unsafe { &mut *(&mut f as *mut [f32; 2] as *mut [u32; 2]) };
    bits[0] ^= 0x8000_0000;
    println!("{:?} {:x?}", f, bits);
}
