// T25 (docs/TORTURE.md): a seeded fuzz of Vec<Item> (push, insert, remove, drain, retain, splice, dedup, sort and more) against a model kept with push and index writes only
#[derive(Clone, Debug, PartialEq)]
struct Item { id: u32, key: i16, w: u64, tag: Option<Box<u8>>, name: String }

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 { let mut x = self.0; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.0 = x; x }
    fn below(&mut self, n: usize) -> usize { if n == 0 { 0 } else { self.next() as usize % n } }
}

// The model: a Vec only ever grown with push and changed with index writes; `len` says how much of it is live.
struct Model { m: Vec<Item>, len: usize }
impl Model {
    fn set(&mut self, i: usize, x: Item) { if i == self.m.len() { self.m.push(x) } else { self.m[i] = x } }
    fn insert(&mut self, at: usize, x: Item) {
        let mut i = self.len;
        while i > at { let prev = self.m[i - 1].clone(); self.set(i, prev); i -= 1; }
        self.set(at, x);
        self.len += 1;
    }
    fn remove(&mut self, at: usize) -> Item {
        let out = self.m[at].clone();
        for i in at..self.len - 1 { self.m[i] = self.m[i + 1].clone(); }
        self.len -= 1;
        out
    }
    fn live(&self) -> &[Item] { &self.m[..self.len] }
    fn retain(&mut self, f: impl Fn(&Item) -> bool) {
        let mut k = 0;
        for i in 0..self.len { if f(&self.m[i]) { self.m[k] = self.m[i].clone(); k += 1; } }
        self.len = k;
    }
    fn dedup_by_key(&mut self, f: impl Fn(&Item) -> i16) {
        if self.len == 0 { return }
        let mut k = 1;
        for i in 1..self.len { if f(&self.m[i]) != f(&self.m[k - 1]) { self.m[k] = self.m[i].clone(); k += 1; } }
        self.len = k;
    }
    // a stable insertion sort with index writes
    fn sort_by(&mut self, less: impl Fn(&Item, &Item) -> bool) {
        for i in 1..self.len {
            let x = self.m[i].clone();
            let mut j = i;
            while j > 0 && less(&x, &self.m[j - 1]) { self.m[j] = self.m[j - 1].clone(); j -= 1; }
            self.m[j] = x;
        }
    }
}

fn item(id: u32, r: &mut Rng) -> Item {
    let key = (r.next() % 13) as i16 - 6;
    let tag = if r.next() % 3 == 0 { Some(Box::new((id % 251) as u8)) } else { None };
    let name = if r.next() % 4 == 0 { format!("n{}é", id) } else { String::new() };
    Item { id, key, w: (id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15), tag, name }
}

fn sum(v: &[Item]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for x in v {
        for b in [x.id as u64, x.key as u64, x.w, x.tag.as_deref().map_or(999, |t| *t as u64), x.name.len() as u64] {
            h = (h ^ b).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

fn main() {
    let mut r = Rng(0x2545_f491);
    let mut v: Vec<Item> = Vec::new();
    let mut model = Model { m: Vec::new(), len: 0 };
    let mut next_id = 0u32;
    let mut mismatches = 0;
    let mut counts = [0u32; 14];
    for step in 0..900 {
        let op = if v.len() > 60 { [1, 2, 3, 4, 7][r.below(5)] } else if v.len() < 25 && r.below(2) == 0 { [0, 1, 5, 12][r.below(4)] } else { r.below(14) };
        counts[op] += 1;
        let mut note = String::new();
        match op {
            0 => { let x = item(next_id, &mut r); next_id += 1; let at = model.len; model.insert(at, x.clone()); v.push(x); }
            1 => { let at = r.below(v.len() + 1); let x = item(next_id, &mut r); next_id += 1; model.insert(at, x.clone()); v.insert(at, x); note = format!("at {at}"); }
            2 => if !v.is_empty() {
                let at = r.below(v.len());
                let a = v.remove(at); let b = model.remove(at);
                if a != b { note = format!("remove returned {} want {}", a.id, b.id); mismatches += 1; }
            },
            3 => {
                let a = r.below(v.len() + 1); let b = a + r.below((v.len() - a) / 3 + 1);
                let got: Vec<Item> = v.drain(a..b).collect();
                let want: Vec<Item> = (a..b).map(|_| model.remove(a)).collect();
                if got != want { note = format!("drain {a}..{b} differs"); mismatches += 1; }
                note.push_str(&format!("{a}..{b} {}", sum(&got) % 1000));
            }
            4 => { let m = 2 + r.below(4) as i16; v.retain(|x| x.key.rem_euclid(m) != 0 || x.id % 3 != 0); model.retain(|x| x.key.rem_euclid(m) != 0 || x.id % 3 != 0); note = format!("mod {m}"); }
            5 => {
                let a = r.below(v.len() + 1); let b = a + r.below((v.len() - a) / 2 + 1);
                let n = r.below(6);
                let new: Vec<Item> = (0..n).map(|_| { next_id += 1; item(next_id - 1, &mut r) }).collect();
                let got: Vec<Item> = v.splice(a..b, new.iter().cloned()).collect();
                let want: Vec<Item> = (a..b).map(|_| model.remove(a)).collect();
                for (k, x) in new.into_iter().enumerate() { model.insert(a + k, x) }
                if got != want { note = format!("splice {a}..{b} returned differs"); mismatches += 1; }
                note.push_str(&format!("{a}..{b}+{n}"));
            }
            6 => { v.dedup_by_key(|x| x.key / 3); model.dedup_by_key(|x| x.key / 3); }
            7 => { v.sort_by_key(|x| x.key); model.sort_by(|a, b| a.key < b.key); }
            8 => { v.sort_unstable_by(|a, b| (b.w >> 40, a.id).cmp(&(a.w >> 40, b.id))); model.sort_by(|a, b| (b.w >> 40, a.id) < (a.w >> 40, b.id)); }
            9 => if !v.is_empty() {
                let at = r.below(v.len());
                let a = v.swap_remove(at);
                let last = model.len - 1;
                let b = model.m[at].clone();
                if at != last { model.m[at] = model.m[last].clone(); }
                model.len -= 1;
                if a != b { note = "swap_remove differs".into(); mismatches += 1; }
            },
            10 => {
                // in place through iter_mut and index writes, the same change on both
                let d = r.below(7) as i16 - 3;
                for x in v.iter_mut() { x.key = x.key.wrapping_add(d); if x.id % 2 == 0 { x.tag = None } }
                for i in 0..model.len { model.m[i].key = model.m[i].key.wrapping_add(d); if model.m[i].id % 2 == 0 { model.m[i].tag = None } }
                note = format!("{d:+}");
            }
            11 => { let n = v.len() / 2 + r.below(v.len() / 2 + 1); v.truncate(n); model.len = model.len.min(n); note = format!("to {n}"); }
            12 => {
                let src: Vec<Item> = v.iter().rev().take(3).cloned().collect();
                v.extend_from_slice(&src);
                for x in src { let at = model.len; model.insert(at, x) }
            }
            _ => {
                if v.len() > 1 { let k = r.below(v.len()); v.rotate_left(k); let c: Vec<Item> = model.live().to_vec(); for i in 0..c.len() { model.m[i] = c[(i + k) % c.len()].clone(); } note = format!("by {k}"); }
                if let Some(x) = v.pop() { let b = model.remove(model.len - 1); if x != b { mismatches += 1; note.push_str(" pop differs"); } }
            }
        }
        let ok = v.as_slice() == model.live();
        if !ok {
            mismatches += 1;
            let i = (0..v.len().max(model.len)).find(|&i| v.get(i) != model.live().get(i)).unwrap_or(0);
            println!("MISMATCH at step {step} op {op}: index {i}: vec {:?} model {:?}", v.get(i).map(|x| x.id), model.live().get(i).map(|x| x.id));
            v = model.live().to_vec();
        }
        if step % 10 == 0 || !note.is_empty() && step % 7 == 0 {
            println!("{step:3} op {op:2} {note:<16} len {:2} sum {:016x} ids {:?}", v.len(), sum(&v), v.iter().take(8).map(|x| x.id).collect::<Vec<_>>());
        }
    }
    println!("ops {:?}", counts);
    println!("final len {} ids {:?}", v.len(), v.iter().map(|x| x.id).collect::<Vec<_>>());
    println!("keys {:?}", v.iter().map(|x| x.key).collect::<Vec<_>>());
    println!("tags {:?}", v.iter().map(|x| x.tag.as_deref().copied()).collect::<Vec<_>>());
    println!("names {:?}", v.iter().filter(|x| !x.name.is_empty()).map(|x| x.name.as_str()).collect::<Vec<_>>());
    println!("checksum {:016x} model {:016x} mismatches {}", sum(&v), sum(model.live()), mismatches);
}
