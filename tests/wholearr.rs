// Pointers to whole arrays: copied with a count of one, and filled with write_bytes.
use std::mem::MaybeUninit;
fn main() {
    let src: [u8; 5] = *b"hello";
    let mut dst = [MaybeUninit::<u8>::uninit(); 5];
    unsafe { (&src as *const [u8; 5] as *const [MaybeUninit<u8>; 5]).copy_to_nonoverlapping(&mut dst as *mut _, 1) }
    let got: Vec<u8> = dst.iter().map(|b| unsafe { b.assume_init() }).collect();
    let mut words = [7u32; 4];
    unsafe { std::ptr::write_bytes(&mut words as *mut [u32; 4], 0, 1) }
    let mut grid = [[1u16; 3]; 2];
    unsafe { std::ptr::copy_nonoverlapping(&grid[0] as *const [u16; 3], &mut grid[1] as *mut [u16; 3], 1) }
    grid[0][0] = 9;
    println!("{:?} {:?} {:?}", std::str::from_utf8(&got), words, grid);
}
