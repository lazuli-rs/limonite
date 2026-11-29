// once_cell's OnceRef, reduced (docs/REFERENCES.md): `set` gets a reference as an argument and keeps it as a raw
// pointer; a second `set` compares against it, and `get` reads through it. With a plain value (u32) and a slice
// reference (&str) behind it.
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

struct OnceRef<'a, T> { inner: AtomicPtr<T>, ghost: std::marker::PhantomData<&'a T> }
impl<'a, T> OnceRef<'a, T> {
    fn new() -> Self { OnceRef { inner: AtomicPtr::new(ptr::null_mut()), ghost: std::marker::PhantomData } }
    fn get(&self) -> Option<&'a T> { let p = self.inner.load(Ordering::Acquire); unsafe { p.as_ref() } }
    fn set(&self, value: &'a T) -> Result<(), ()> {
        let p = value as *const T as *mut T;
        self.inner.compare_exchange(ptr::null_mut(), p, Ordering::AcqRel, Ordering::Acquire).map(|_| ()).map_err(|_| ())
    }
    fn holds(&self, value: &T) -> bool { ptr::eq(self.inner.load(Ordering::Acquire), value) }
}

fn main() {
    let (a, b) = (7u32, 7u32);
    let cell: OnceRef<u32> = OnceRef::new();
    println!("{:?} {:?} {:?}", cell.get(), cell.set(&a), cell.set(&b));
    println!("{:?} {} {}", cell.get(), cell.holds(&a), cell.holds(&b));
    let s: OnceRef<&str> = OnceRef::new();
    println!("{:?} {:?} {:?}", s.set(&"false"), s.set(&"true"), s.get());
}
