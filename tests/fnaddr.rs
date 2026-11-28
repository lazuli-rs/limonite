// function pointers kept as integers and turned back (futures 0.1's compat layer, callback tables)
use std::sync::atomic::{AtomicUsize, Ordering};
fn double(x: u32) -> u32 { x * 2 }
fn triple(x: u32) -> u32 { x * 3 }
static HOOK: AtomicUsize = AtomicUsize::new(0);
fn set(f: fn(u32) -> u32) { HOOK.store(f as usize, Ordering::SeqCst) }
fn call(x: u32) -> Option<u32> {
    let a = HOOK.load(Ordering::SeqCst);
    if a == 0 { return None }
    let f: fn(u32) -> u32 = unsafe { std::mem::transmute(a) };
    Some(f(x))
}
fn main() {
    println!("{:?}", call(5));
    set(double);
    println!("{:?}", call(5));
    set(triple);
    println!("{:?}", call(5));
    let (a, b) = (double as usize, triple as usize);
    println!("{} {} {}", a != b, a != 0, a == double as usize);
    let p = double as *const ();
    let g: fn(u32) -> u32 = unsafe { std::mem::transmute(p) };
    println!("{}", g(21));
    sentinel::run();
}

// sentinel function pointers made from integers in a constant, compared and never called (futures 0.1)
#[allow(dead_code)]
mod sentinel {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    static GET: AtomicUsize = AtomicUsize::new(0);
    pub fn init(get: fn() -> *mut u8) { GET.store(get as usize, SeqCst) }
    pub fn is_get(f: usize) -> bool { GET.load(SeqCst) == f }
    pub fn run() {
        let get = unsafe { std::mem::transmute::<usize, fn() -> *mut u8>(0x1) };
        init(get);
        println!("sentinel {} {}", is_get(1), is_get(2));
    }
}
