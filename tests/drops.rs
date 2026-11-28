use std::cell::{Cell, RefCell}; use std::rc::Rc;
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0) } }
struct Pair { a: D, b: D }
enum E { One(D), Two(D, D), None }
fn make(n: &'static str) -> D { println!("make {n}"); D(n) }
fn maybe(flag: bool) { let d = make("cond"); if flag { drop(d); println!("after") } println!("end maybe") }
fn early(n: i32) -> i32 { let _a = make("e1"); if n > 0 { return n } let _b = make("e2"); 0 }
fn main() {
    let _x = make("x"); let y = make("y"); { let _z = make("z"); println!("inner") } drop(y);
    maybe(true); maybe(false); early(1); early(0);
    let p = Pair { a: make("pa"), b: make("pb") }; let Pair { a, .. } = p; println!("moved a"); drop(a);
    let mut v = vec![make("v0"), make("v1"), make("v2")]; let r = v.remove(1); println!("removed"); v.truncate(1); println!("truncated"); v.push(make("v3")); drop(r); v.clear(); println!("cleared");
    let mut o = Some(make("o")); o = None; println!("none {}", o.is_none()); o = Some(make("o2")); let t = o.take(); println!("taken {}", t.is_some());
    let mut e = E::Two(make("t1"), make("t2")); e = E::One(make("one")); println!("replaced"); if let E::One(d) = e { println!("got {}", d.0) } e = E::None; match e { E::None => println!("is none"), _ => {} }
    let b: Box<dyn Fn()> = { let d = make("cap"); Box::new(move || println!("call {}", d.0)) }; b(); drop(b);
    let rc = Rc::new(make("rc")); let rc2 = rc.clone(); drop(rc); println!("still {}", Rc::strong_count(&rc2)); drop(rc2);
    let cell = RefCell::new(vec![make("in cell")]); cell.borrow_mut().pop(); println!("popped"); cell.borrow_mut().push(make("again"));
    let c = Cell::new(3); c.set(c.get() + 1); println!("{}", c.replace(9) + c.get());
    for d in vec![make("l1"), make("l2"), make("l3")] { if d.0 == "l2" { break } println!("loop {}", d.0) }
    let arr = [make("a1"), make("a2")]; for d in arr { println!("it {}", d.0) }
    let t = (make("tu1"), make("tu2")); let (m, _) = t; println!("partial"); drop(m);
    let s: Vec<D> = vec![make("m1"), make("m2")].into_iter().filter(|d| d.0 == "m2").collect(); println!("len {}", s.len());
    let _ = make("ignored"); let _keep = make("kept"); println!("done");
}
