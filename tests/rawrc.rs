// Rc/Arc through raw pointers: into_raw, from_raw, increment/decrement_strong_count, as_ptr, ptr_eq.
use std::rc::Rc;
use std::sync::Arc;

#[derive(Debug)]
struct Big { name: String, n: u32 }
impl Drop for Big { fn drop(&mut self) { println!("drop {}", self.name) } }

// a handle that keeps an Arc as a thin pointer, the way minijinja and wakers do
struct Handle { ptr: *const (), inc: unsafe fn(*const ()), dec: unsafe fn(*const ()), get: unsafe fn(*const ()) -> String }
unsafe fn inc<T>(p: *const ()) { unsafe { Arc::increment_strong_count(p as *const T) } }
unsafe fn dec<T>(p: *const ()) { unsafe { Arc::decrement_strong_count(p as *const T) } }
unsafe fn get(p: *const ()) -> String { unsafe { format!("{:?}", &*(p as *const Big)) } }
impl Handle {
    fn new(b: Big) -> Handle { Handle { ptr: Arc::into_raw(Arc::new(b)) as *const (), inc: inc::<Big>, dec: dec::<Big>, get } }
    fn show(&self) -> String { unsafe { (self.get)(self.ptr) } }
}
impl Clone for Handle { fn clone(&self) -> Handle { unsafe { (self.inc)(self.ptr) }; Handle { ..*self } } }
impl Drop for Handle { fn drop(&mut self) { unsafe { (self.dec)(self.ptr) } } }

fn main() {
    let a = Arc::new(Big { name: "a".into(), n: 1 });
    let p = Arc::into_raw(a.clone());
    println!("{} {}", unsafe { (*p).n }, Arc::strong_count(&a));
    unsafe { Arc::increment_strong_count(p) };
    println!("{}", Arc::strong_count(&a));
    unsafe { Arc::decrement_strong_count(p) };
    let back = unsafe { Arc::from_raw(p) };
    println!("{} {} {}", Arc::ptr_eq(&a, &back), Arc::strong_count(&a), std::ptr::eq(Arc::as_ptr(&a), &*back));
    drop(back);

    let r = Rc::new(41u32);
    let q = Rc::into_raw(r.clone());
    let r2 = unsafe { Rc::from_raw(q) };
    println!("{} {} {}", *r2 + 1, Rc::strong_count(&r), Rc::ptr_eq(&r, &r2));
    drop(r2);
    println!("{}", Rc::strong_count(&r));

    let h = Handle::new(Big { name: "h".into(), n: 7 });
    let h2 = h.clone();
    println!("{} {}", h.show(), h2.show());
    drop(h);
    println!("one handle left");
    drop(h2);
    println!("end, a has {}", Arc::strong_count(&a));
}
