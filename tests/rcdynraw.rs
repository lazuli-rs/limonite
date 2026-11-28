// Rc, Arc and Weak of unsized values through raw pointers: into_raw/from_raw, increment/decrement_strong_count.
// std moves the value's pointer back by its offset to find the block; a trait object's value, or a slice's, has no
// offset to move by, and before this the recovered Rc was silently wrong (ptr_eq false, counts lost).
use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::{Rc, Weak};
use std::sync::Arc;
trait Shape { fn area(&self) -> u32; fn grow(&mut self); }
struct Sq(u32);
impl Shape for Sq { fn area(&self) -> u32 { self.0 * self.0 } fn grow(&mut self) { self.0 += 1 } }
impl Drop for Sq { fn drop(&mut self) { println!("drop Sq({})", self.0) } }

fn plain() {
    let f: Rc<dyn Fn(u32) -> u32> = Rc::new(|x| x + 1);
    let keep = f.clone();
    let p = Rc::into_raw(f);
    let g = unsafe { Rc::from_raw(p) };
    println!("{} {} {}", g(41), Rc::strong_count(&keep), Rc::ptr_eq(&g, &keep));
    drop(g);
    println!("{}", Rc::strong_count(&keep));
    let d: Arc<dyn Debug> = Arc::new(vec![1, 2, 3]);
    let q = Arc::into_raw(d.clone());
    unsafe { Arc::increment_strong_count(q) };
    println!("{}", Arc::strong_count(&d));
    let e = unsafe { Arc::from_raw(q) };
    println!("{:?} {}", e, Arc::strong_count(&d));
    unsafe { Arc::decrement_strong_count(q) };
    drop(e);
    println!("{}", Arc::strong_count(&d));
    let s: Rc<str> = Rc::from("hello");
    let r = Rc::into_raw(s.clone());
    let s2 = unsafe { Rc::from_raw(r) };
    println!("{} {}", s2, Rc::strong_count(&s));
    let sl: Rc<[u16]> = Rc::from(vec![4u16, 5]);
    let r = Rc::into_raw(sl.clone());
    let sl2 = unsafe { Rc::from_raw(r) };
    println!("{:?} {}", sl2, Rc::strong_count(&sl));
}

fn objects() {
    // a closure with captures: its environment is an object
    let name = String::from("x");
    let n = 5u32;
    let f: Rc<dyn Fn(u32) -> String> = Rc::new(move |k| format!("{name}{}", k + n));
    let keep = f.clone();
    let p = Rc::into_raw(f);
    let g = unsafe { Rc::from_raw(p) };
    println!("{} {} {}", g(1), Rc::strong_count(&keep), Rc::ptr_eq(&g, &keep));
    println!("{}", std::ptr::addr_eq(Rc::as_ptr(&g), Rc::as_ptr(&keep)));
    drop(g);
    // RefCell<dyn Trait>, mutated after the round trip
    let s: Rc<RefCell<dyn Shape>> = Rc::new(RefCell::new(Sq(3)));
    let q = Rc::into_raw(s.clone());
    let s2 = unsafe { Rc::from_raw(q) };
    s2.borrow_mut().grow();
    println!("{} {}", s.borrow().area(), Rc::strong_count(&s));
    drop(s2);
    // get_mut through a recovered Rc<dyn Trait>
    let b: Rc<dyn Shape> = Rc::new(Sq(2));
    let r = Rc::into_raw(b);
    let mut b = unsafe { Rc::from_raw(r) };
    Rc::get_mut(&mut b).unwrap().grow();
    println!("{}", b.area());
    drop(b);
    // Weak<dyn Trait> through raw pointers
    let a: Rc<dyn Shape> = Rc::new(Sq(7));
    let w = Rc::downgrade(&a);
    let wp = Weak::into_raw(w);
    let w2 = unsafe { Weak::from_raw(wp) };
    println!("{} {}", w2.upgrade().map(|x| x.area()).unwrap_or(0), Rc::weak_count(&a));
    drop(a);
    println!("{}", w2.upgrade().is_none());
    // Arc<dyn Debug> of a struct, Arc<str>, Rc<[String]>
    let d: Arc<dyn Debug> = Arc::new(Sq(9).0);
    let e = unsafe { Arc::from_raw(Arc::into_raw(d.clone())) };
    println!("{:?} {}", e, Arc::strong_count(&d));
    let t: Arc<str> = Arc::from("text");
    let t2 = unsafe { Arc::from_raw(Arc::into_raw(t.clone())) };
    println!("{} {}", t2, Arc::strong_count(&t));
    let v: Rc<[String]> = Rc::from(vec!["a".to_string(), "b".to_string()]);
    let v2 = unsafe { Rc::from_raw(Rc::into_raw(v.clone())) };
    println!("{:?} {}", v2, Rc::strong_count(&v));
    let u: Rc<[u64]> = Rc::from(vec![1u64 << 40, 3]);
    let u2 = unsafe { Rc::from_raw(Rc::into_raw(u.clone())) };
    println!("{:?} {}", u2, Rc::strong_count(&u));
}

fn weaks() {
    let w: Weak<dyn Debug> = Weak::<u32>::new();
    let p = w.into_raw();
    let w2 = unsafe { Weak::from_raw(p) };
    println!("{} {}", w2.upgrade().is_none(), w2.strong_count());
    let a: Rc<[u16]> = Rc::from(vec![1u16, 2, 3]);
    let w = Rc::downgrade(&a);
    let w3 = unsafe { Weak::from_raw(w.into_raw()) };
    println!("{:?} {}", w3.upgrade(), Rc::weak_count(&a));
    let s: Arc<str> = Arc::from("hi");
    let ws = Arc::downgrade(&s);
    let ws2 = unsafe { std::sync::Weak::from_raw(ws.into_raw()) };
    println!("{:?} {}", ws2.upgrade(), Arc::weak_count(&s));
    let f: Arc<dyn Fn() -> u8 + Send + Sync> = Arc::new(|| 7);
    let wf = Arc::downgrade(&f);
    let wf2 = unsafe { std::sync::Weak::from_raw(wf.into_raw()) };
    println!("{}", wf2.upgrade().unwrap()());
}

fn main() {
    plain();
    objects();
    weaks();
}
