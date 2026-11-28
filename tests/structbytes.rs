// The bytes of plain #[repr(C)] structs, read and written through pointers, and transmutes to numbers.
use std::mem::{offset_of, size_of, transmute};

#[repr(C)] #[derive(Clone, Copy, Debug)]
struct Pair { lo: u16, hi: u16, tag: [u8; 4] }
#[repr(C)] #[derive(Clone, Copy, Debug)]
struct Outer { a: u8, p: Pair, z: u32 }
#[repr(C, align(8))] #[derive(Clone, Copy, Debug, PartialEq)]
struct Dur { secs: i64, nanos: i32, pad: u32 }

fn bytes_of<T>(t: &T) -> &[u8] { unsafe { std::slice::from_raw_parts((t as *const T).cast::<u8>(), size_of::<T>()) } }

fn main() {
    let p = Pair { lo: 0x1234, hi: 0xabcd, tag: *b"rust" };
    println!("{:?}", bytes_of(&p));
    let o = Outer { a: 9, p, z: 0xdeadbeef };
    println!("{:?} {}", bytes_of(&o), offset_of!(Outer, z));
    // nine bytes from the middle, the way `time` formats digits
    let mid: [u8; 6] = unsafe { *(&raw const o).byte_add(offset_of!(Outer, p) + 2).cast() };
    println!("{mid:?}");
    let n = unsafe { (&raw const p).cast::<u8>().add(4).read() };
    println!("{}", n as char);

    // writing one byte through a *mut u8 changes the field it lies in
    let mut q = p;
    unsafe {
        let b = (&raw mut q).cast::<u8>();
        b.add(1).write(0x99);
        *b.add(5) = b'U';
    }
    println!("{:x} {:?}", q.lo, std::str::from_utf8(&q.tag).unwrap());

    // structs and numbers of the same size
    let d = Dur { secs: -5, nanos: 250, pad: 0 };
    let x: i128 = unsafe { transmute(d) };
    println!("{x:x}");
    let back: Dur = unsafe { transmute(x) };
    println!("{:?} {}", back, back == d);
    let w: u64 = unsafe { transmute(Pair { lo: 1, hi: 2, tag: [3, 4, 5, 6] }) };
    println!("{w:#x}");
    let pp: Pair = unsafe { transmute(0x0102030405060708u64) };
    println!("{pp:?}");

}
