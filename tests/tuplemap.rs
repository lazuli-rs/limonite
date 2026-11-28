// HashMaps whose buckets are tuples (a raw-memory cast to a tuple type, which has no class of its own)
use std::collections::HashMap;
fn main() {
    let mut m: HashMap<u32, (u32, Vec<u32>)> = HashMap::new();
    for i in 0..50u32 { m.insert(i, (i * 2, vec![i])); }
    for i in 0..50u32 { m.entry(i % 7).or_insert((0, vec![])).1.push(i); }
    let mut k: Vec<_> = m.iter().map(|(a, (b, c))| (*a, *b, c.len())).collect();
    k.sort();
    println!("{:?}", &k[..8]);
    let mut p: HashMap<(u32, u32), String> = HashMap::new();
    for i in 0..20u32 { p.insert((i, i + 1), format!("e{i}")); }
    println!("{:?} {}", p.get(&(3, 4)), p.len());
    set::run();
}
// (a set's buckets are (T, ()): the cast names T's class)
#[allow(dead_code)]
mod set {
    use std::collections::HashSet;
    #[derive(Debug)]
    pub struct Foo(pub &'static str, pub i32);
    impl PartialEq for Foo { fn eq(&self, o: &Self) -> bool { self.0 == o.0 } }
    impl Eq for Foo {}
    impl std::hash::Hash for Foo { fn hash<H: std::hash::Hasher>(&self, h: &mut H) { self.0.hash(h) } }
    pub fn run() {
        let mut s = HashSet::new();
        println!("{:?}", s.replace(Foo("a", 1)));
        println!("{:?} {}", s.replace(Foo("a", 2)), s.len());
        println!("{:?}", s.get(&Foo("a", 0)));
    }
}
