// A sort of structs with an array field where the program uses addresses: std's stack scratch (a byte array field of
// AlignedStorage, registered as a field) cast to the elements' type is raw memory, not container_of of its owner
#[derive(Debug, Clone, PartialEq)] struct B { h: u64, k: String, v: [u8; 2] }
fn main() {
    let mut v: Vec<B> = (0..300u64).map(|i| B { h: (i * 7919) % 101, k: format!("k{i}"), v: [i as u8, 1] }).collect();
    v.sort_by(|x, y| x.h.cmp(&y.h));
    println!("{:?} {:?}", &v[..2], v.windows(2).all(|w| w[0].h <= w[1].h));
    let mut w: Vec<(String, u32)> = (0..300u32).map(|i| (format!("{}", i * 37 % 300), i)).collect(); w.sort(); println!("{:?}", &w[..3]);
    let p = &v[0] as *const B; println!("{}", p.is_null());
}
