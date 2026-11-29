// T28 (docs/TORTURE.md): BTreeMap<String, Box<dyn Tr>> deep enough for internal nodes: range queries, range_mut, split_off, append, entry, retain, pops, with drops counted
use std::cell::Cell;
use std::collections::BTreeMap;
use std::ops::Bound::{self, Excluded, Included, Unbounded};

thread_local! { static DROPS: Cell<u32> = const { Cell::new(0) }; static DROPSUM: Cell<u64> = const { Cell::new(0) }; }

trait Tr {
    fn describe(&self) -> String;
    fn weight(&self) -> u64;
    fn bump(&mut self, by: i64);
}
struct Num(i64);
struct Word { s: String, n: u8 }
struct Pair(u8, u16);
struct Unit;
struct Counted { id: u32, inner: Box<dyn Tr> }

impl Tr for Num {
    fn describe(&self) -> String { format!("Num({})", self.0) }
    fn weight(&self) -> u64 { self.0.unsigned_abs() }
    fn bump(&mut self, by: i64) { self.0 = self.0.wrapping_mul(3).wrapping_add(by) }
}
impl Tr for Word {
    fn describe(&self) -> String { format!("Word({:?}x{})", self.s, self.n) }
    fn weight(&self) -> u64 { self.s.len() as u64 * self.n as u64 }
    fn bump(&mut self, by: i64) { self.n = self.n.wrapping_add(by as u8); if by % 2 == 0 { self.s.push('ß') } }
}
impl Tr for Pair {
    fn describe(&self) -> String { format!("Pair({},{})", self.0, self.1) }
    fn weight(&self) -> u64 { self.0 as u64 + self.1 as u64 }
    fn bump(&mut self, by: i64) { std::mem::swap(&mut self.0, &mut (self.1 as u8).wrapping_add(by as u8)); self.1 = self.1.rotate_left(3) }
}
impl Tr for Unit {
    fn describe(&self) -> String { "Unit".into() }
    fn weight(&self) -> u64 { 1 }
    fn bump(&mut self, _: i64) {}
}
impl Tr for Counted {
    fn describe(&self) -> String { format!("C{}[{}]", self.id, self.inner.describe()) }
    fn weight(&self) -> u64 { self.inner.weight() + self.id as u64 }
    fn bump(&mut self, by: i64) { self.inner.bump(by + 1) }
}
impl Drop for Counted {
    fn drop(&mut self) { DROPS.with(|d| d.set(d.get() + 1)); DROPSUM.with(|d| d.set(d.get() + self.id as u64)); }
}

fn make(i: u32) -> Box<dyn Tr> {
    let inner: Box<dyn Tr> = match i % 4 {
        0 => Box::new(Num(i as i64 * 7 - 300)),
        1 => Box::new(Word { s: format!("w{}", i % 10), n: (i % 7) as u8 }),
        2 => Box::new(Pair(i as u8, (i * 31) as u16)),
        _ => Box::new(Unit),
    };
    if i % 5 == 0 { Box::new(Counted { id: i, inner }) } else { inner }
}
fn key(i: u32) -> String {
    match i % 9 {
        0 => format!("é{:03}", i),
        1 => format!("日{:03}", i),
        _ => format!("k{:03}", i),
    }
}
fn drops() -> (u32, u64) { (DROPS.with(|d| d.get()), DROPSUM.with(|d| d.get())) }
fn total(m: &BTreeMap<String, Box<dyn Tr>>) -> u64 { m.values().map(|v| v.weight()).fold(0u64, |a, w| a.wrapping_mul(31).wrapping_add(w)) }
fn keys<'a>(it: impl Iterator<Item = (&'a String, &'a Box<dyn Tr>)>) -> Vec<&'a str> { it.map(|(k, _)| k.as_str()).collect() }

fn main() {
    let mut m: BTreeMap<String, Box<dyn Tr>> = BTreeMap::new();
    // insert in a scrambled order so the tree splits in many places
    for j in 0..240u32 { let i = (j * 97) % 240; m.insert(key(i), make(i)); }
    println!("len {} total {} first {:?} last {:?}", m.len(), total(&m), m.first_key_value().map(|(k, v)| (k, v.describe())), m.last_key_value().map(|(k, v)| (k, v.describe())));
    // replacing values drops the old ones
    for i in [0u32, 5, 10, 15, 200] { let old = m.insert(key(i), Box::new(Num(-(i as i64)))); println!("replaced {} was {}", key(i), old.map_or("none".into(), |o| o.describe())); }
    println!("drops {:?}", drops());

    // ranges with every kind of bound
    let bounds: [(Bound<&str>, Bound<&str>); 7] = [
        (Included("k050"), Excluded("k060")),
        (Excluded("k050"), Included("k060")),
        (Unbounded, Excluded("k003")),
        (Included("k238"), Unbounded),
        (Excluded("k239"), Unbounded),
        (Included("k1"), Excluded("k11")),
        (Included("é"), Excluded("日")),
    ];
    for b in bounds {
        let r: Vec<&str> = keys(m.range::<str, _>(b));
        println!("{:?}: {} {:?}", b, r.len(), &r[..r.len().min(6)]);
    }
    let rev: Vec<String> = m.range::<str, _>((Included("k100"), Excluded("k130"))).rev().step_by(4).map(|(k, v)| format!("{k}={}", v.describe())).collect();
    println!("rev {:?}", rev);
    let mut it = m.range::<str, _>((Included("k070"), Included("k080")));
    println!("both ends {:?} {:?} {:?}", it.next().map(|x| x.0), it.next_back().map(|x| x.0), it.count());

    // range_mut through the vtable
    for (k, v) in m.range_mut::<str, _>((Included("k020"), Excluded("k045"))) { v.bump(k.len() as i64); }
    println!("bumped {:?}", m.range::<str, _>((Included("k020"), Excluded("k030"))).map(|(_, v)| v.describe()).collect::<Vec<_>>());

    // split_off at a key that is present and at one that is not
    let mut hi = m.split_off("k150");
    println!("split lo {} hi {} hi first {:?} lo last {:?}", m.len(), hi.len(), hi.keys().next(), m.keys().next_back());
    let mut top = hi.split_off("k19");
    println!("split hi {} top {} top first {:?}", hi.len(), top.len(), top.keys().next());
    let multi = top.split_off("é");
    println!("top {} multibyte {} {:?}", top.len(), multi.len(), multi.keys().take(4).collect::<Vec<_>>());
    top.extend(multi);

    // retain drops what it removes
    let before = drops();
    hi.retain(|k, v| { v.bump(1); !k.ends_with('5') && v.weight() % 3 != 0 });
    println!("hi after retain {} drops {:?} -> {:?}", hi.len(), before, drops());

    // entry API
    for i in [3u32, 4, 1000, 1001, 151, 152] {
        let k = key(i);
        let e = m.entry(k.clone()).or_insert_with(|| Box::new(Word { s: format!("new{i}"), n: 1 }));
        e.bump(2);
        println!("entry {} -> {}", k, e.describe());
    }
    if let std::collections::btree_map::Entry::Occupied(o) = m.entry(key(100)) { let (k, v) = o.remove_entry(); println!("removed {} {}", k, v.describe()); }

    // append everything back, then pop from both ends
    m.append(&mut hi);
    m.append(&mut top);
    println!("appended len {} hi {} top {} total {}", m.len(), hi.len(), top.len(), total(&m));
    for _ in 0..5 {
        let a = m.pop_first().map(|(k, v)| format!("{k}:{}", v.describe()));
        let b = m.pop_last().map(|(k, v)| format!("{k}:{}", v.describe()));
        println!("pop {:?} {:?}", a, b);
    }
    // remove a stretch through range keys, so the tree merges nodes
    let gone: Vec<String> = m.range::<str, _>((Included("k030"), Excluded("k120"))).map(|(k, _)| k.clone()).collect();
    for k in &gone { m.remove(k.as_str()); }
    println!("removed {} now {} drops {:?}", gone.len(), m.len(), drops());
    println!("all {:?}", m.keys().step_by(9).collect::<Vec<_>>());
    println!("descr {:?}", m.values().rev().take(8).map(|v| v.describe()).collect::<Vec<_>>());
    println!("total {}", total(&m));
    // a map keyed by the trait objects' weights, iterated in order
    let by_w: BTreeMap<u64, Vec<&str>> = m.iter().fold(BTreeMap::new(), |mut acc, (k, v)| { acc.entry(v.weight() % 17).or_insert_with(Vec::new).push(k.as_str()); acc });
    println!("by weight {:?}", by_w.iter().map(|(w, ks)| (*w, ks.len())).collect::<Vec<_>>());
    drop(by_w);
    drop(m);
    println!("end drops {:?}", drops());
}
