// make_mut of a shared Rc or Arc of a slice or str, and of a sized value (found by the torture tests, T19: std's
// UniqueRcUninit wrote the counts into raw bytes and found its value by a byte offset; patch-std.py)
use std::rc::Rc; use std::sync::Arc;
#[derive(Debug, Clone, PartialEq)] struct P { x: u8, s: String }
fn main() {
    let a: Arc<[u32]> = Arc::from(vec![1, 2]); let mut b = Arc::clone(&a); Arc::make_mut(&mut b)[0] = 9; println!("{:?} {:?}", a, b);
    let s: Rc<str> = Rc::from("héllo"); let mut t = Rc::clone(&s); Rc::make_mut(&mut t).make_ascii_uppercase(); println!("{} {} {}", s, t, Rc::strong_count(&s));
    let v: Rc<[P]> = Rc::from(vec![P { x: 1, s: "a".into() }, P { x: 2, s: "b".into() }]); let mut w = v.clone();
    Rc::make_mut(&mut w)[1].s.push('!'); println!("{:?} {:?} {}", v, w, Rc::ptr_eq(&v, &w));
    let mut u = Rc::new(P { x: 5, s: "z".into() }); let k = u.clone(); Rc::make_mut(&mut u).x = 6; println!("{:?} {:?}", u, k);
    let mut only: Rc<[u8]> = Rc::from(&b"ab"[..]); Rc::make_mut(&mut only)[0] = b'X'; println!("{:?}", only);
}
