// an array of u32 written as bytes through a pointer cast (rand_chacha's results buffer): the writes reach the u32s
pub struct Array64<T>([T; 64]);
fn fill(out: &mut [u8; 256]) {
    for (i, c) in out.chunks_exact_mut(16).enumerate() { c.copy_from_slice(&[i as u8 + 1; 16]) }
}
fn fill_words(out: &mut [u8]) {
    for (i, w) in out.chunks_exact_mut(4).enumerate() { w.copy_from_slice(&(i as u32 * 0x01010101).to_le_bytes()) }
}
fn main() {
    let mut r = [0u32; 64];
    fill(unsafe { &mut *(&mut r as *mut [u32; 64] as *mut [u8; 256]) });
    println!("{:x} {:x} {:x}", r[0], r[4], r[63]);
    let mut a = Array64([0u32; 64]);
    fill(unsafe { &mut *(&mut a as *mut Array64<u32> as *mut [u8; 256]) });
    println!("{:x} {:x}", a.0[0], a.0[63]);
    let mut b = Array64([0u32; 64]);
    fill_words(unsafe { &mut *(&mut b as *mut Array64<u32> as *mut [u8; 256]) });
    println!("{:x} {:x} {:x}", b.0[0], b.0[1], b.0[63]);
    let bytes: &[u8; 256] = unsafe { &*(&b as *const Array64<u32> as *const [u8; 256]) };
    println!("{} {}", bytes[4], bytes[255]);
}
