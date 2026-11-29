// A Vec's element addresses after it grows past the range its addresses had (docs/ADDRESSES.md): natively a growing
// Vec moves, so its elements never share an address with another allocation; and the offsets from its start stay
// index * size.
fn main() {
    let mut v: Vec<(u32, u32)> = vec![(0, 0)];
    let a0 = v.as_ptr() as usize;
    let w: Vec<(u32, u32)> = vec![(9, 9)];
    let b0 = w.as_ptr() as usize;
    for i in 1..40 { v.push((i, i)) }
    let clash = (0..v.len()).any(|i| &v[i] as *const (u32, u32) as usize == b0);
    let base = v.as_ptr() as usize;
    let offsets_ok = (0..v.len()).all(|i| &v[i] as *const (u32, u32) as usize - base == i * 8);
    println!("{} {} {}", clash, offsets_ok, a0 != 0);
    // a bare reference to an element, after the array moved, agrees with the element's pointer
    let r = &v[30];
    println!("{}", (r as *const (u32, u32) as usize - v.as_ptr() as usize) / 8);
    println!("{}", w[0].0 + v[39].1);
}
