// cloning a HashMap of Copy tuples (hashbrown copies the buckets as raw memory): the clone has its own entries
// (itertools' duplicates clones its iterator, map included)
use std::collections::HashMap;
fn main() {
    let ks = [1u8, 2, 3];
    let mut m: HashMap<&u8, bool> = HashMap::new();
    for k in &ks { m.insert(k, false); }
    let c = m.clone();
    *m.get_mut(&2).unwrap() = true;
    let mut a: Vec<_> = m.iter().map(|(k, v)| (**k, *v)).collect(); a.sort();
    let mut b: Vec<_> = c.iter().map(|(k, v)| (**k, *v)).collect(); b.sort();
    println!("{a:?}\n{b:?}");
    let mut p: HashMap<u32, (u16, char)> = (0..20).map(|i| (i, (i as u16, 'a'))).collect();
    let q = p.clone();
    p.get_mut(&7).unwrap().1 = 'z';
    println!("{:?} {:?}", p[&7], q[&7]);
}
