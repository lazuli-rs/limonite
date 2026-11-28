// Copies between byte buffers, unaligned writes and byte views of numbers (the paths serde_json's float printing uses).
use std::ptr;

fn digits(v: u64, extra: bool) -> String {
    let mut buf = [0u8; 24];
    let p = buf.as_mut_ptr();
    unsafe {
        *p = b'-';
        let at = p.add(extra as usize);
        // two u64s at an offset that may be unaligned
        ptr::write_unaligned(at as *mut [u64; 2], [0x3837363534333231 + v, 0x3030303030303030]);
        *at.add(16) = b'9';
        // shift left by one to make room, the way a decimal point is inserted
        ptr::copy(p.add(1), p, 4);
        *p.add(1) = b'.';
        // the exponent comes from the bytes of a number
        let e: u64 = 0x0000_0004_3132_2b65; // "e+21", length in the high bits
        ptr::copy_nonoverlapping((&e as *const u64).cast::<u8>(), p.add(18), 4);
    }
    let mut out = Vec::new();
    out.extend_from_slice(&buf[..22]);
    out.iter().map(|&b| if b == 0 { '_' } else { b as char }).collect()
}

fn main() {
    println!("{}", digits(0, false));
    println!("{}", digits(1, true));
    // copy within one buffer, overlapping both ways
    let mut a = *b"abcdefghij";
    unsafe { ptr::copy(a.as_ptr(), a.as_mut_ptr().add(2), 6) }
    println!("{}", std::str::from_utf8(&a).unwrap());
    unsafe { ptr::copy(a.as_ptr().add(3), a.as_mut_ptr(), 6) }
    println!("{}", std::str::from_utf8(&a).unwrap());
    // a sorted copy of a vector of chars, after the buffer has been seen as bytes
    let v: Vec<char> = "dcba".chars().collect();
    let mut w = v.clone();
    let bytes = unsafe { std::slice::from_raw_parts(w.as_ptr().cast::<u8>(), 4) };
    println!("{:?}", bytes);
    w.sort();
    println!("{v:?} {}", w.iter().collect::<String>());
    // numbers read back out of unaligned bytes
    let mut raw = [0u8; 11];
    unsafe { ptr::write_unaligned(raw.as_mut_ptr().add(3) as *mut u64, 0x1122334455667788) }
    let back = unsafe { ptr::read_unaligned(raw.as_ptr().add(3) as *const u64) };
    println!("{raw:?} {back:#x}");
}
