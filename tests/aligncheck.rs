// Alignment checks on addresses (memchr's `ptr as usize & (USIZE_BYTES - 1)`): an allocation is aligned, and the low
// bits follow its offset; the same address as a whole compares as before.
fn main() {
    let v: Vec<u8> = (0..64).collect();
    let w: Vec<u32> = (0..16).collect();
    let mut ok = true;
    for i in 0..32 {
        let p = unsafe { v.as_ptr().add(i) };
        ok &= (p as usize & 3) == (i & 3) && (p as usize % 4) == (i % 4);
        let q = unsafe { w.as_ptr().add(i / 4) };
        ok &= (q as usize & 3) == 0 && (q as usize & 7) == ((i / 4) * 4) & 7;
    }
    let s = &v[5..];
    let a = s.as_ptr() as usize;
    println!("{} {} {}", ok, a & 1, (a - v.as_ptr() as usize));
    println!("{:?}", memchr_like(&v[3..], 40));
}
fn memchr_like(h: &[u8], n: u8) -> Option<usize> {
    let start = h.as_ptr();
    let align = start as usize & 3;
    let mut i = if align == 0 { 0 } else { 4 - align };
    for j in 0..i.min(h.len()) { if h[j] == n { return Some(j) } }
    while i < h.len() { if h[i] == n { return Some(i) } i += 1 }
    None
}
