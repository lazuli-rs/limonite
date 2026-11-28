// Arc/Rc of a zero-sized value through into_raw and from_raw (type erasure as minijinja's DynObject does it)
use std::rc::Rc;
use std::sync::Arc;

struct Erased { ptr: *const (), call: fn(*const ()) -> usize, drop: fn(*const ()) }

fn erase<F: Fn() -> usize + 'static>(f: Arc<F>) -> Erased {
    Erased {
        ptr: Arc::into_raw(f) as *const (),
        call: |p| { let a = std::mem::ManuallyDrop::new(unsafe { Arc::<F>::from_raw(p as *const F) }); (**a)() + Arc::strong_count(&a) },
        drop: |p| unsafe { drop(Arc::<F>::from_raw(p as *const F)) },
    }
}

fn main() {
    let f = Arc::new(|| 40usize);
    let keep = f.clone();
    let e = erase(f);
    println!("{}", (e.call)(e.ptr));
    (e.drop)(e.ptr);
    println!("{}", Arc::strong_count(&keep));
    let r = Rc::new(());
    let p = Rc::into_raw(r.clone());
    println!("{}", Rc::strong_count(&r));
    unsafe { Rc::increment_strong_count(p) };
    println!("{}", Rc::strong_count(&r));
    unsafe { Rc::decrement_strong_count(p); drop(Rc::from_raw(p)) };
    println!("{}", Rc::strong_count(&r));
}
