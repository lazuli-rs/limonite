// Rc counts that the JS backend skips where nothing can see them (compiler/src/rcfree.rs): every count a program can
// observe must keep its value, and every observable drop must run when it does natively.
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

thread_local! { static LOG: RefCell<Vec<String>> = RefCell::new(Vec::new()); }
fn log(s: String) { LOG.with(|l| l.borrow_mut().push(s)) }
fn flush(what: &str) { let l = LOG.with(|l| std::mem::take(&mut *l.borrow_mut())); println!("{what}: {}", l.join(", ")) }

/// a drop a program sees
struct Loud(&'static str);
impl Drop for Loud { fn drop(&mut self) { log(format!("drop {}", self.0)) } }
/// no Drop of its own, but holds one
struct Holder { name: &'static str, inner: Rc<Loud> }
/// nothing observable: its counts can go
#[derive(Clone, Debug, PartialEq)]
struct Plain { n: i32, v: Vec<u8> }
/// a tree whose drops are unobservable
struct Node { val: i32, kids: RefCell<Vec<Rc<Node>>>, parent: RefCell<Weak<Node>> }

trait Shape { fn area(&self) -> i32; }
trait Named: Shape { fn name(&self) -> String; }
struct Sq(i32, Loud);
impl Shape for Sq { fn area(&self) -> i32 { self.0 * self.0 } }
impl Named for Sq { fn name(&self) -> String { format!("sq{}", self.0) } }
struct Quiet(i32);
impl Shape for Quiet { fn area(&self) -> i32 { self.0 } }

fn observable_drops() {
    let a = Rc::new(Loud("a"));
    let b = a.clone();
    let c = Rc::clone(&b);
    drop(a); log("after a".into());
    drop(b); log("after b".into());
    drop(c); log("after c".into());
    flush("rc of a Drop type");
    // inside a struct without Drop, inside a Vec, inside an Option
    let inner = Rc::new(Loud("inner"));
    let h = Rc::new(Holder { name: "h", inner: inner.clone() });
    drop(inner); log("inner dropped once".into());
    let v = vec![h.clone(), h.clone()];
    drop(h); log(format!("v has {}", v.len()));
    let o = Some(v[0].clone());
    drop(v); log(format!("o is {}", o.as_ref().unwrap().name));
    drop(o);
    flush("nested");
    // a closure holding one, behind Rc<dyn Fn>
    let l = Loud("captured");
    let f: Rc<dyn Fn() -> i32> = Rc::new(move || { let _ = &l; 7 });
    let g = f.clone();
    log(format!("f() = {}", f()));
    drop(f); log("f dropped".into());
    log(format!("g() = {}", g()));
    drop(g);
    flush("dyn Fn");
    // a Box<dyn> made an Rc<dyn> (no unsizing of an Rc: only the vtable says what is inside)
    let bx: Box<dyn Named> = Box::new(Sq(3, Loud("sq")));
    let rn: Rc<dyn Named> = Rc::from(bx);
    let rn2 = rn.clone();
    log(format!("{} {}", rn.name(), rn2.area()));
    drop(rn); log("rn dropped".into());
    drop(rn2);
    flush("from box");
    // a slice of them
    let s: Rc<[Loud]> = Rc::from(vec![Loud("s0"), Loud("s1")]);
    let s2 = s.clone();
    drop(s); log(format!("s2 len {}", s2.len()));
    drop(s2);
    flush("Rc<[Loud]>");
}

fn count_readers() {
    // get_mut, make_mut, try_unwrap, into_inner, unwrap_or_clone, the counts
    let mut a = Rc::new(Plain { n: 1, v: vec![1] });
    log(format!("get_mut alone {}", Rc::get_mut(&mut a).is_some()));
    let b = a.clone();
    log(format!("get_mut shared {}", Rc::get_mut(&mut a).is_some()));
    log(format!("strong {} weak {}", Rc::strong_count(&a), Rc::weak_count(&a)));
    Rc::make_mut(&mut a).n = 2;
    log(format!("make_mut copied: a {} b {} same {}", a.n, b.n, Rc::ptr_eq(&a, &b)));
    log(format!("strong a {} b {}", Rc::strong_count(&a), Rc::strong_count(&b)));
    let b2 = b.clone();
    let r = Rc::try_unwrap(b);
    log(format!("try_unwrap shared ok {}", r.is_ok()));
    let b = r.unwrap_err();
    drop(b2);
    log(format!("try_unwrap alone {:?}", Rc::try_unwrap(b).map(|p| p.n)));
    let c = Rc::new(5u32);
    let c2 = c.clone();
    log(format!("into_inner shared {:?}", Rc::into_inner(c)));
    log(format!("into_inner last {:?}", Rc::into_inner(c2)));
    let d = Rc::new(String::from("d"));
    let d2 = d.clone();
    let s = Rc::unwrap_or_clone(d);
    log(format!("unwrap_or_clone {s} {}", Rc::strong_count(&d2)));
    flush("readers");
    // Weak::upgrade, Weak's counts
    let w;
    {
        let x = Rc::new(Cell::new(9));
        w = Rc::downgrade(&x);
        let w2 = w.clone();
        log(format!("upgrade live {:?} strong {} weak {}", w.upgrade().map(|c| c.get()), w.strong_count(), w.weak_count()));
        drop(w2);
        log(format!("weak after drop {}", Rc::weak_count(&x)));
    }
    log(format!("upgrade dead {:?} strong {} weak {}", w.upgrade().map(|c| c.get()), w.strong_count(), w.weak_count()));
    let e: Weak<u8> = Weak::new();
    log(format!("dangling {:?} {}", e.upgrade(), e.strong_count()));
    flush("weak");
    // counted through another payload type: Rc<C> read, the same allocation as Rc<dyn Fn>
    let k = Rc::new(move |x: i32| x + 1);
    let dk: Rc<dyn Fn(i32) -> i32> = k.clone();
    let dk2 = dk.clone();
    log(format!("strong through dyn {} {}", Rc::strong_count(&k), dk2(1)));
    drop(dk); drop(dk2);
    log(format!("strong after {}", Rc::strong_count(&k)));
    flush("unsized");
}

fn skipped() {
    // shared mutation through clones that nothing counts
    let shared = Rc::new(RefCell::new(vec![1, 2, 3]));
    let mut all = vec![];
    for i in 0..100 { let s = shared.clone(); s.borrow_mut().push(i); all.push(s); }
    all.truncate(3);
    log(format!("len {} sum {}", shared.borrow().len(), shared.borrow().iter().sum::<i32>()));
    // a tree with parent links that are never upgraded
    let root = Rc::new(Node { val: 1, kids: RefCell::new(vec![]), parent: RefCell::new(Weak::new()) });
    for i in 0..5 {
        let k = Rc::new(Node { val: i, kids: RefCell::new(vec![]), parent: RefCell::new(Weak::new()) });
        *k.parent.borrow_mut() = Rc::downgrade(&root);
        root.kids.borrow_mut().push(k.clone());
        let w = k.parent.borrow().clone();
        drop(w);
    }
    let total: i32 = root.kids.borrow().iter().map(|k| k.val).sum::<i32>() + root.val;
    log(format!("tree total {total}"));
    // a cycle through new_cyclic, never upgraded
    struct Me { me: Weak<Me>, n: i32 }
    let m = Rc::new_cyclic(|w| Me { me: w.clone(), n: 4 });
    let m2 = m.clone();
    log(format!("cyclic {} {}", m2.n, m.me.ptr_eq(&Rc::downgrade(&m2))));
    // dyn Fn and dyn Shape with nothing to drop
    let q: Rc<dyn Shape> = Rc::new(Quiet(6));
    let fs: Vec<Rc<dyn Fn(i32) -> i32>> = vec![Rc::new(|x| x * 2), Rc::new(move |x| x + total)];
    let fs2 = fs.clone();
    log(format!("dyn {} {} {}", q.clone().area(), fs2[0](3), fs2[1](1)));
    // Plain compared and printed
    let p = Rc::new(Plain { n: 3, v: vec![7] });
    let p2 = p.clone();
    log(format!("{:?} {}", p2, p == p2));
    // Any and downcast
    let any: Rc<dyn Any> = Rc::new(41i64);
    let n: Rc<i64> = any.clone().downcast().unwrap();
    log(format!("downcast {}", *n + 1));
    flush("skipped");
}

fn w_val(b: &Rc<u32>) -> u32 { **b }
/// a count read in generic code
fn peek<T: ?Sized>(r: &Rc<T>) -> (usize, usize) { (Rc::strong_count(r), Rc::weak_count(r)) }
struct Quiet2 { s: String }
struct Ring { me: Weak<Ring>, n: i32 }
struct Loud2(i32);
impl Drop for Loud2 { fn drop(&mut self) { log(format!("drop2 {}", self.0)) } }

fn more() {
    let q = Rc::new(Quiet2 { s: "q".into() });
    let q2 = q.clone();
    let w = Rc::downgrade(&q2);
    log(format!("{} peek {:?}", q.s, peek(&q)));
    drop(q2); drop(w);
    log(format!("peek {:?}", peek(&q)));
    // new_cyclic, upgraded
    let r = Rc::new_cyclic(|w| Ring { me: w.clone(), n: 8 });
    log(format!("ring {} {}", r.n, r.me.upgrade().map(|x| x.n).unwrap_or(-1)));
    let w = r.me.clone();
    drop(r);
    log(format!("ring gone {}", w.upgrade().is_none()));
    // an observable drop behind dyn Any, through a downcast
    let a: Rc<dyn Any> = Rc::new(Loud2(1));
    let a2 = a.clone();
    let l: Rc<Loud2> = a2.downcast().ok().unwrap();
    drop(a); log("a dropped".into());
    log(format!("l {}", l.0));
    drop(l);
    // Option<Rc<..>> replaced: the old one's drop runs at the assignment
    let slot: RefCell<Option<Rc<Loud2>>> = RefCell::new(Some(Rc::new(Loud2(2))));
    let keep = slot.borrow().clone();
    *slot.borrow_mut() = Some(Rc::new(Loud2(3)));
    log("replaced".into());
    drop(keep);
    log("kept one dropped".into());
    *slot.borrow_mut() = None;
    flush("more");
}

fn raw_pointers() {
    // into_raw / from_raw keep the counts of what goes through them
    let a = Rc::new(Loud("raw"));
    let p = Rc::into_raw(a.clone());
    unsafe { Rc::increment_strong_count(p) };
    log(format!("raw strong {}", Rc::strong_count(&a)));
    unsafe { Rc::decrement_strong_count(p) };
    let back = unsafe { Rc::from_raw(p) };
    log(format!("back strong {}", Rc::strong_count(&back)));
    drop(back); drop(a);
    flush("raw");
    // a payload type changed through a raw pointer: W's clones must count, since u32's count is read
    #[repr(transparent)] struct W(u32);
    let w = Rc::new(W(5));
    let w2 = w.clone();
    let b = unsafe { Rc::from_raw(Rc::into_raw(w) as *const u32) };
    log(format!("through raw {} {}", *b, Rc::strong_count(&b)));
    drop(w2);
    log(format!("after {} {}", Rc::strong_count(&b), w_val(&b)));
    // identity by address
    let x = Rc::new(Plain { n: 0, v: vec![] });
    let y = x.clone();
    log(format!("same address {}", Rc::as_ptr(&x) == Rc::as_ptr(&y)));
    flush("as_ptr");
}

fn main() {
    observable_drops();
    count_readers();
    skipped();
    raw_pointers();
    more();
}
