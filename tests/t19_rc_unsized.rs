// T19 (docs/TORTURE.md): Rc<str>, Arc<[Point]>, Rc<dyn Tr>, Rc::into_raw/from_raw (the container_of of an unsized tail), Rc::ptr_eq, Weak of unsized values
use std::any::Any;
use std::cell::Cell;
use std::rc::{Rc, Weak};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point { x: i32, y: i32 }

trait Tr {
    fn describe(&self) -> String;
    fn bump(&self) -> u64;
}
struct Counter { name: &'static str, n: Cell<u64> }
struct Pair(u8, u64);
impl Tr for Counter {
    fn describe(&self) -> String { format!("counter {} at {}", self.name, self.n.get()) }
    fn bump(&self) -> u64 { self.n.set(self.n.get() * 3 + 1); self.n.get() }
}
impl Tr for Pair {
    fn describe(&self) -> String { format!("pair {} {:#x}", self.0, self.1) }
    fn bump(&self) -> u64 { self.1.rotate_left(self.0 as u32) }
}
impl Tr for str {
    fn describe(&self) -> String { format!("str {self:?}") }
    fn bump(&self) -> u64 { self.len() as u64 }
}
impl Drop for Counter { fn drop(&mut self) { println!("drop counter {} {}", self.name, self.n.get()); } }

fn main() {
    // Rc<str>: from &str, from String, clones share, ptr_eq tells copies from equal strings
    let a: Rc<str> = Rc::from("héllo wörld");
    let b = Rc::clone(&a);
    let c: Rc<str> = Rc::from(String::from("héllo wörld"));
    println!("str {} {} len {} eq {} {} ptr_eq {} {} strong {}", a, &b[1..3], a.len(), a == c, *a == *c, Rc::ptr_eq(&a, &b),
        Rc::ptr_eq(&a, &c), Rc::strong_count(&a));
    let wa: Weak<str> = Rc::downgrade(&a);
    // into_raw gives the str's own pointer; from_raw must find the counts again
    let raw: *const str = Rc::into_raw(b);
    let s: &str = unsafe { &*raw };
    println!("raw str {s} {} upper {}", s.len(), s.to_uppercase());
    println!("raw str same data {} {}", raw as *const u8 == a.as_ptr(), std::ptr::eq(raw, &*a));
    unsafe { Rc::increment_strong_count(raw) };
    println!("strong after increment {}", Rc::strong_count(&a));
    let b2 = unsafe { Rc::from_raw(raw) };
    let b3 = unsafe { Rc::from_raw(raw) };
    println!("from_raw {} ptr_eq {} {} strong {} weak {}", b2, Rc::ptr_eq(&b2, &a), Rc::ptr_eq(&b3, &a), Rc::strong_count(&a), Rc::weak_count(&a));
    drop(b2);
    drop(b3);
    drop(a);
    println!("weak str upgrade {:?} strong {}", wa.upgrade(), wa.strong_count());
    drop(c);
    println!("weak str after last {:?} {}", wa.upgrade(), wa.strong_count());
    let empty: Rc<str> = Rc::from("");
    let e2: Rc<str> = "".into();
    println!("empty {:?} {} {}", empty, empty.len(), *empty == *e2);

    // Arc<[Point]>: from Vec, from iterator, make_mut copies on write, raw round trip by element
    let pts: Arc<[Point]> = Arc::from(vec![Point { x: 1, y: 2 }, Point { x: -3, y: 4 }, Point { x: 5, y: -6 }]);
    let pts2 = Arc::clone(&pts);
    let collected: Arc<[Point]> = (0..4).map(|i| Point { x: i * i, y: -i }).collect();
    println!("arc slice {:?} len {} {} ptr_eq {} {}", pts, pts.len(), collected.len(), Arc::ptr_eq(&pts, &pts2), Arc::ptr_eq(&pts, &collected));
    let raw: *const [Point] = Arc::into_raw(pts2);
    unsafe {
        let first = raw as *const Point;
        let sl: &[Point] = &*raw;
        println!("raw slice len {} {} [1] {:?} [2] via add {:?} sum x {}", raw.len(), sl.len(), sl[1], *first.add(2),
            sl.iter().map(|p| p.x).sum::<i32>());
        println!("raw slice same data {} {}", first == pts.as_ptr(), std::ptr::eq(raw, &*pts));
    }
    let back = unsafe { Arc::from_raw(raw) };
    println!("arc from_raw {:?} ptr_eq {} strong {}", back[2], Arc::ptr_eq(&back, &pts), Arc::strong_count(&pts));
    let mut mine = Arc::clone(&pts);
    Arc::make_mut(&mut mine)[0].x = 100;
    println!("make_mut copied: {:?} vs {:?} ptr_eq {} strong {} {}", mine[0], pts[0], Arc::ptr_eq(&mine, &pts), Arc::strong_count(&pts),
        Arc::strong_count(&mine));
    let mut solo: Arc<[Point]> = Arc::from(&pts[1..]);
    let before = Arc::as_ptr(&solo) as *const Point;
    Arc::make_mut(&mut solo)[1].y = 77;
    println!("make_mut in place: {:?} same {}", solo, before == Arc::as_ptr(&solo) as *const Point);
    if let Some(m) = Arc::get_mut(&mut solo) { m.reverse(); }
    println!("get_mut reversed {:?}", solo);
    let w = Arc::downgrade(&back);
    drop(back);
    println!("arc weak {} {:?}", w.strong_count(), w.upgrade().map(|p| p[0]));
    let empty: Arc<[Point]> = Arc::from(Vec::new());
    println!("arc empty {} {:?}", empty.len(), empty);

    // Rc<dyn Tr>: from concrete Rcs and from Box<dyn Tr>; raw round trip keeps the vtable
    let ctr = Rc::new(Counter { name: "c", n: Cell::new(1) });
    let d1: Rc<dyn Tr> = ctr.clone();
    let d2: Rc<dyn Tr> = Rc::new(Pair(12, 0x0123_4567_89ab_cdef));
    let d3: Rc<dyn Tr> = Rc::from(Box::new(Counter { name: "boxed", n: Cell::new(5) }) as Box<dyn Tr>);
    let d4: Rc<dyn Tr> = { let s: Rc<str> = Rc::from("dyn str"); let r: Rc<dyn Tr> = Rc::new(Pair(0, s.len() as u64)); r };
    let all = vec![d1.clone(), d2.clone(), d3.clone(), d4];
    for (i, d) in all.iter().enumerate() { println!("dyn {i} {} -> {}", d.describe(), d.bump()); }
    println!("dyn ptr_eq {} {} counts {} {}", Rc::ptr_eq(&d1, &all[0]), Rc::ptr_eq(&d1, &d2), Rc::strong_count(&ctr), Rc::strong_count(&d3));
    println!("dyn same object as concrete {}", std::ptr::addr_eq(Rc::as_ptr(&d1), Rc::as_ptr(&ctr)));
    let raw: *const dyn Tr = Rc::into_raw(d1);
    println!("raw dyn {} {}", unsafe { (*raw).describe() }, unsafe { (*raw).bump() });
    let wd: Weak<dyn Tr> = unsafe { Rc::increment_strong_count(raw); Rc::downgrade(&Rc::from_raw(raw)) };
    let d1 = unsafe { Rc::from_raw(raw) };
    println!("dyn back {} ptr_eq {} strong {} weak {} upgrade {}", d1.describe(), Rc::ptr_eq(&d1, &all[0]), Rc::strong_count(&ctr),
        Rc::weak_count(&ctr), wd.upgrade().map(|d| d.describe()).unwrap_or_default());
    unsafe { Rc::increment_strong_count(Rc::as_ptr(&d1)) };
    println!("after increment {}", Rc::strong_count(&ctr));
    unsafe { Rc::decrement_strong_count(Rc::as_ptr(&d1)) };
    println!("after decrement {}", Rc::strong_count(&ctr));
    drop(all);
    drop(d1);
    drop(d2);
    println!("ctr alone {} weak dyn {}", Rc::strong_count(&ctr), wd.strong_count());
    drop(ctr);
    println!("weak dyn after {}", wd.upgrade().is_none());
    drop(d3);

    // str: !Sized, so an Rc<str> can't become an Rc<dyn Tr>, but its methods run on it; an Rc<Box<dyn Tr>> holds a dyn by box
    let boxed: Rc<Box<dyn Tr>> = Rc::new(Box::new(Pair(1, 2)));
    let pb = Box::new(Pair(3, "plain".len() as u64));
    let viastr: &dyn Tr = &*pb;
    let rs: Rc<str> = Rc::from(&"a str as Tr"[2..]);
    println!("nested {} {} {} {}", boxed.describe(), viastr.describe(), <str as Tr>::describe(&rs), rs.bump());

    // Rc<dyn Any>: downcast keeps the allocation
    let any: Rc<dyn Any> = Rc::new(Point { x: 9, y: 8 });
    let any2 = any.clone();
    let p: Rc<Point> = any.downcast::<Point>().unwrap();
    println!("downcast {:?} strong {} wrong {}", p, Rc::strong_count(&p), any2.clone().downcast::<u32>().is_err());
    let raw_any: *const dyn Any = Rc::into_raw(any2);
    let back: Rc<dyn Any> = unsafe { Rc::from_raw(raw_any) };
    println!("any raw back {:?} ptr_eq {}", back.downcast_ref::<Point>(), std::ptr::addr_eq(Rc::as_ptr(&back), Rc::as_ptr(&p)));

    // Rc<[T]> of non-Copy elements: drops each once, in order
    let names: Rc<[String]> = ["one", "two", "three"].iter().map(|s| s.to_string()).collect();
    let names2 = names.clone();
    let r: *const [String] = Rc::into_raw(names2);
    let names3 = unsafe { Rc::from_raw(r) };
    println!("rc [String] {:?} {} {}", names3, Rc::strong_count(&names), unsafe { (*r).concat() });
    let counters: Rc<[Counter]> = Rc::from(vec![Counter { name: "s0", n: Cell::new(0) }, Counter { name: "s1", n: Cell::new(1) }]);
    counters[1].bump();
    let cr = Rc::into_raw(counters);
    let counters = unsafe { Rc::from_raw(cr) };
    println!("counters {}", counters.iter().map(|c| c.describe()).collect::<Vec<_>>().join(", "));
    drop(counters);
    println!("end");
}
