// Vec and String capacities follow RawVec's rules (they can be observed). Asking for too much: programs/panics/capoverflow.rs
fn caps<T: Clone>(x: T) -> Vec<usize> {
    let mut v: Vec<T> = Vec::new();
    let mut out = vec![v.capacity()];
    for _ in 0..20 { v.push(x.clone()); if out.last() != Some(&v.capacity()) { out.push(v.capacity()) } }
    v.reserve(100); out.push(v.capacity());
    v.reserve_exact(500); out.push(v.capacity());
    v.shrink_to_fit(); out.push(v.capacity());
    out
}
fn main() {
    println!("{:?}", caps(1u8));
    println!("{:?}", caps(1u32));
    println!("{:?}", caps(1u64));
    println!("{:?}", caps(String::from("x")));
    println!("{:?}", caps([0u8; 2000]));
    let mut s = String::new(); s.push('a'); println!("{}", s.capacity());
    s.reserve(10); println!("{}", s.capacity());
    let mut w = Vec::with_capacity(3); w.extend_from_slice(&[1u16, 2, 3, 4]); println!("{}", w.capacity());
    let mut b: Vec<u8> = vec![1, 2, 3];
    println!("{:?}", b.try_reserve(usize::MAX).is_err());
    println!("{:?} {}", b.try_reserve(100), b.capacity());
    println!("{:?} {}", b.try_reserve_exact(300), b.capacity());
    let mut o: Vec<String> = Vec::new();
    println!("{:?} {}", o.try_reserve_exact(7), o.capacity());
    println!("{}", o.try_reserve(usize::MAX / 2).unwrap_err());
}
