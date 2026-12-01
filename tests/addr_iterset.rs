// Pointers to elements of a type whose addresses the program uses, made by std's iterator inside fold and chained
// adaptors (the address analysis's nextPtr route, and a NonNull element pointer): each records where it sits, so an
// object never has two addresses; an address-keyed set counts each element once (fuzz set 9, docs/STORED.md)
use std::collections::{HashMap, HashSet};
struct S0 { f0: bool, f1: bool, f2: i32 }
fn main() {
    let v: Vec<S0> = (0..4).map(|i| S0 { f0: i % 2 == 0, f1: false, f2: i }).collect();
    let n = v.len(); let base = v.as_ptr() as usize; let sz = std::mem::size_of::<S0>();
    let at = |p: &S0| (p as *const S0 as usize - base) / sz;
    let set: HashSet<*const S0> = v.iter().chain(v.iter().take(3 % n)).map(|r| r as *const S0).collect();
    let mut m: HashMap<usize, usize> = HashMap::new(); for r in v.iter() { let l = m.len(); m.insert(at(r), l); }
    println!("set {} sz {} map {}", set.len(), sz, m.len());
    let mut ps: Vec<usize> = v.iter().chain(v.iter().take(2)).map(|r| r as *const S0 as usize - base).collect(); ps.sort(); println!("{:?}", ps);
    println!("{}", v[1].f2 + v[0].f0 as i32 + v[3].f1 as i32);
}
