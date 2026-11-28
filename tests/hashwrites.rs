// integer writes into DefaultHasher (SipHash) give the same hashes as natively, mixed with byte writes and partial tails
use std::hash::{Hasher, DefaultHasher};
fn h(f: impl Fn(&mut DefaultHasher)) -> u64 { let mut x = DefaultHasher::new(); f(&mut x); x.finish() }
fn main() {
    println!("{:x}", h(|x| x.write_u64(5)));
    println!("{:x}", h(|x| x.write_u32(5)));
    println!("{:x}", h(|x| { x.write_u32(5); x.write_u32(7) }));
    println!("{:x}", h(|x| { x.write_u8(1); x.write_u64(9); x.write_u16(3) }));
    println!("{:x}", h(|x| { x.write(b"abc"); x.write_u32(5); x.write_usize(77) }));
    println!("{:x} {:x}", h(|x| x.write_u32(1)), h(|x| x.write_u32(1)));
}
