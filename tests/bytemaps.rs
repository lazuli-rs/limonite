// HashMaps whose bucket (key, value) starts with a byte, so the bucket pointer comes from casting the control bytes.
use std::collections::{HashMap, HashSet};
fn main() {
    let mut m: HashMap<u8, u8> = HashMap::new();
    for i in 0..40u8 { m.insert(i % 13, i); }
    let mut v: Vec<_> = m.iter().map(|(k, v)| (*k, *v)).collect(); v.sort();
    println!("{} {:?}", m.len(), &v[..4]);
    let mut g: HashMap<u8, Vec<u8>> = HashMap::new();
    for i in 0..20u8 { g.entry(i % 3).or_default().push(i) }
    let mut keys: Vec<_> = g.into_iter().map(|(k, v)| (k, v.len(), v.iter().copied().max())).collect(); keys.sort();
    println!("{keys:?}");
    let a: HashMap<(u8, u8), bool> = (0..9u8).map(|i| ((i / 3, i % 3), i % 2 == 0)).collect();
    let b = a.clone();
    println!("{} {:?}", a == b, a.get(&(2, 2)));
    let s: HashSet<u8> = "hello world".bytes().collect();
    let mut s2: Vec<_> = s.into_iter().collect(); s2.sort();
    println!("{s2:?}");
}
