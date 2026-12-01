// References to elements made through iterator adaptors (enumerate, chain, zip), stored and read back: their positions
// from their addresses (fuzz set 9, docs/STORED.md)
use std::collections::HashSet;
#[derive(Debug)] struct P { x: u32, y: u64 }
fn main() {
    let v: Vec<P> = (0..4).map(|i| P { x: i, y: i as u64 * 3 }).collect();
    let base = v.as_ptr() as usize;
    let at = |p: &P| (p as *const P as usize - base) / std::mem::size_of::<P>();
    let mut kept: Vec<&P> = Vec::new();
    for (k, e) in v.iter().enumerate() { if k % 2 == 1 { kept.push(e) } }
    println!("enumerate {:?}", kept.iter().map(|r| at(r)).collect::<Vec<_>>());
    let set: HashSet<*const P> = v.iter().chain(v.iter().take(2)).map(|r| r as *const P).collect();
    println!("set {}", set.len());
    let zipped: Vec<&P> = v.iter().zip(v.iter().skip(1)).map(|(a, _)| a).collect();
    println!("zip {:?}", zipped.iter().map(|r| at(r)).collect::<Vec<_>>());
    println!("{}", v[0].x + v[3].y as u32);
}
