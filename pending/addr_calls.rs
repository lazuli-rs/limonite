// References to objects that are elements, across calls (docs/ADDRESSES.md): passed to a function, returned from one,
// called directly, through a function pointer and through a `dyn` method; and slab's `key_of` over its enum entries.
use std::mem::size_of;
struct P { x: u32, y: u32 }
fn index_of(base: *const P, item: &P) -> usize { (item as *const P as usize - base as usize) / size_of::<P>() }
fn later(a: &P, b: &P) -> bool { a as *const P > b as *const P }
fn pick(v: &[P], i: usize) -> &P { &v[i] }
fn largest(v: &[P]) -> &P { v.iter().max_by_key(|p| p.x).unwrap() }

trait Locate { fn locate(&self, base: *const P, item: &P) -> usize; }
struct ByAddress;
impl Locate for ByAddress { fn locate(&self, base: *const P, item: &P) -> usize { index_of(base, item) } }
struct ByValue;
impl Locate for ByValue { fn locate(&self, _base: *const P, item: &P) -> usize { item.x as usize } }

// slab's key_of: an element's payload, against the storage's start
#[allow(dead_code)]
enum Entry<T> { Vacant(usize), Occupied(T) }
struct Slab<T> { entries: Vec<Entry<T>> }
impl<T> Slab<T> {
    fn get(&self, k: usize) -> Option<&T> { match &self.entries[k] { Entry::Occupied(t) => Some(t), Entry::Vacant(_) => None } }
    fn key_of(&self, present: &T) -> usize {
        let base = self.entries.as_ptr() as usize;
        let at = present as *const T as usize;
        assert!(at >= base);
        let k = (at - base) / size_of::<Entry<T>>();
        assert!(k < self.entries.len());
        k
    }
}

fn main() {
    let ps = vec![P { x: 1, y: 2 }, P { x: 9, y: 4 }, P { x: 5, y: 6 }];
    println!("direct {} {} {}", later(&ps[2], &ps[0]), later(&ps[0], &ps[2]), index_of(ps.as_ptr(), &ps[2]));
    println!("returned {} {}", index_of(ps.as_ptr(), pick(&ps, 2)), index_of(ps.as_ptr(), largest(&ps)));
    let f: fn(*const P, &P) -> usize = index_of;
    let g: fn(&P, &P) -> bool = later;
    println!("fn pointer {} {} {}", g(&ps[2], &ps[0]), g(&ps[0], &ps[2]), f(ps.as_ptr(), &ps[2]));
    let table: [fn(*const P, &P) -> usize; 2] = [index_of, |_, p| p.y as usize];
    println!("table {:?}", table.iter().map(|h| h(ps.as_ptr(), &ps[1])).collect::<Vec<_>>());
    let ls: Vec<Box<dyn Locate>> = vec![Box::new(ByAddress), Box::new(ByValue)];
    println!("dyn {:?}", ls.iter().map(|l| l.locate(ps.as_ptr(), &ps[2])).collect::<Vec<_>>());
    let c = |p: &P| index_of(ps.as_ptr(), p);
    println!("closure {} {:?}", c(&ps[1]), ps.iter().map(|p| index_of(ps.as_ptr(), p)).collect::<Vec<_>>());

    let slab = Slab { entries: vec![Entry::Occupied(P { x: 1, y: 1 }), Entry::Vacant(0), Entry::Occupied(P { x: 3, y: 3 })] };
    println!("slab {} {}", slab.key_of(slab.get(2).unwrap()), slab.key_of(slab.get(0).unwrap()));
    let names = Slab { entries: vec![Entry::Vacant(1), Entry::Occupied(String::from("a")), Entry::Occupied(String::from("b"))] };
    println!("slab of strings {} {}", names.key_of(names.get(1).unwrap()), names.key_of(names.get(2).unwrap()));
    let nums = Slab { entries: vec![Entry::Occupied(7u64), Entry::Vacant(0), Entry::Occupied(8u64)] };
    println!("slab of numbers {} {}", nums.key_of(nums.get(0).unwrap()), nums.key_of(nums.get(2).unwrap()));
    println!("{}", ps.iter().map(|p| p.x + p.y).sum::<u32>());
}
