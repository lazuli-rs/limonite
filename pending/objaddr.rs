// The address of an object (a tuple, a struct) that is an element of an array, against the array's start: natively
// its index times the size. In the JS output a reference to such an element is the object itself, which doesn't know
// where it sits, so its address is a number of its own and the difference is garbage, silently (found 2026-11-28
// while building docs/REFERENCES.md step 4; slab's key_of over a struct type would hit it). The fix is probably the
// same as for plain values: a pointer beside the reference, for the ones whose address is used.
fn main() {
    let pairs = [(1u32, 2u32), (3, 4), (5, 6)];
    let p = &pairs[1] as *const (u32, u32) as usize;
    println!("{}", (p - pairs.as_ptr() as usize) / 8);
    let v = vec![(1u32, 2u32), (3, 4)];
    println!("{}", (&v[1] as *const (u32, u32) as usize - v.as_ptr() as usize) / 8);
}
