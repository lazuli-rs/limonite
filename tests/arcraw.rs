// Arc and Rc through raw pointers erased to *const () and back (minijinja's dynamic objects do this).
use std::rc::Rc;
use std::sync::Arc;
struct Obj { name: String, n: u32 }
fn main() {
    let a = Arc::new(Obj { name: "a".into(), n: 7 });
    let raw = Arc::into_raw(a.clone()) as *const ();
    unsafe {
        Arc::increment_strong_count(raw as *const Obj);
        println!("{}", Arc::strong_count(&a));
        let back = Arc::from_raw(raw as *const Obj);
        println!("{} {} {}", back.name, back.n, Arc::strong_count(&a));
        Arc::decrement_strong_count(raw as *const Obj);
        drop(back);
    }
    println!("{}", Arc::strong_count(&a));
    let r = Rc::new(5u64);
    let p = Rc::into_raw(r) as *const ();
    let r2 = unsafe { Rc::from_raw(p as *const u64) };
    println!("{} {}", r2, Rc::strong_count(&r2));
}
