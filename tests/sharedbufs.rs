// Several temporaries made from the same constant array (an uninitialized buffer, as itoa's Buffer::new() is), each
// written through a pointer: each must have its own bytes, and the constant must not change.
use std::mem::MaybeUninit;
const EMPTY: [MaybeUninit<u8>; 24] = [MaybeUninit::uninit(); 24];
const TABLE: [u8; 20] = *b"00010203040506070809";
struct Buf { bytes: [MaybeUninit<u8>; 24] }
impl Buf {
    fn new() -> Buf { Buf { bytes: EMPTY } }
    fn put(&mut self, n: u32) -> &str {
        let mut i = 24; let mut n = n;
        let p = self.bytes.as_mut_ptr() as *mut u8;
        loop { i -= 1; unsafe { *p.add(i) = b'0' + (n % 10) as u8 } n /= 10; if n == 0 { break } }
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p.add(i), 24 - i)) }
    }
}
fn main() {
    println!("{} {} {}", Buf::new().put(255), Buf::new().put(4_000_000_000), Buf::new().put(7));
    let mut t = TABLE; t[0] = b'x';
    println!("{} {}", std::str::from_utf8(&t).unwrap(), std::str::from_utf8(&TABLE).unwrap());
}
