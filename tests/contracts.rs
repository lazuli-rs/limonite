use std::collections::HashMap; use std::collections::hash_map::RandomState; use std::hash::{BuildHasher, Hash, Hasher}; use std::hint::black_box as bb; use std::cell::Cell;
thread_local!(static CALLS: Cell<u32> = Cell::new(0));
#[derive(Clone, Debug)] struct Ci(String);
impl PartialEq for Ci { fn eq(&self, o: &Ci) -> bool { self.0.eq_ignore_ascii_case(&o.0) } } impl Eq for Ci {}
impl Hash for Ci { fn hash<H: Hasher>(&self, h: &mut H) { self.0.to_ascii_lowercase().hash(h) } }
struct Bad; struct BadH; impl BuildHasher for Bad { type Hasher = BadH; fn build_hasher(&self) -> BadH { BadH } } impl Hasher for BadH { fn finish(&self) -> u64 { CALLS.with(|c| c.set(c.get() + 1)); 7 } fn write(&mut self, _: &[u8]) {} }
fn main() {
    println!("string capacity {}", String::with_capacity(bb(100)).capacity() >= 100);
    let mut s = String::from("ab"); s.reserve(50); println!("string reserve {}", s.capacity() >= 52); s.shrink_to_fit(); println!("shrink {}", s.capacity() >= 2);
    println!("vec capacity {} {}", Vec::<u32>::with_capacity(bb(9)).capacity() >= 9, Vec::<String>::with_capacity(bb(9)).capacity() >= 9); let mut v = vec![String::new()]; v.reserve(20); println!("vec reserve {}", v.capacity() >= 21);
    println!("map capacity {}", HashMap::<u8, u8>::with_capacity(bb(30)).capacity() >= 30);
    let (a, b) = (bb(5), bb(5)); println!("ptr eq same {} different {}", std::ptr::eq(&a, &a), std::ptr::eq(&a, &b)); 
    let r1: &Option<u8> = &bb(None); println!("ptr eq option {}", std::ptr::eq(r1, r1)); let st: &'static str = bb("x"); println!("ptr eq str {}", std::ptr::eq(st, st)); let rc = std::rc::Rc::new(3); println!("rc ptr_eq {} {}", std::rc::Rc::ptr_eq(&rc, &rc.clone()), std::rc::Rc::ptr_eq(&rc, &std::rc::Rc::new(3)));
    let mut m: HashMap<Ci, i32> = HashMap::new(); m.insert(Ci("Key".into()), 1); m.insert(Ci("kEY".into()), 2); println!("custom eq {} {:?}", m.len(), m.get(&Ci("KEY".into())));
    let mut h: HashMap<u32, u32, Bad> = HashMap::with_hasher(Bad); for i in 0..20 { h.insert(i, i); } println!("custom hasher {} {:?} {}", h.len(), h.get(&7), CALLS.with(|c| c.get()) > 20);
    let rs = RandomState::new(); println!("same state same hash {} {}", rs.hash_one("a") == rs.hash_one(String::from("a")), rs.hash_one(1u8) == rs.hash_one(2u8)); println!("hash uses 64 bits {}", (0..64u32).map(|i| rs.hash_one(i)).any(|x| x >> 32 != 0));
    println!("order varies between maps {}", { let k: Vec<Vec<u32>> = (0..8).map(|_| (0..40).map(|x| (x, ())).collect::<HashMap<u32, ()>>().into_keys().collect()).collect(); k.iter().any(|x| *x != k[0]) });
    let mut d = vec![3, 1, 2]; let n = Cell::new(0); d.sort_by(|a, b| { n.set(n.get() + 1); a.cmp(b) }); println!("sort {d:?} {}", n.get() >= 2); println!("type size {} {}", size_of::<HashMap<u8, u8>>(), size_of::<String>()); println!("align of str {}", "abcd".as_ptr() as usize != 0); println!("lower {} {}", "İΑΣ".to_lowercase(), "ß".to_uppercase());
}
