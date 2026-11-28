// `dyn Fn`/`dyn FnMut` pointers kept as JS functions (compiler/src/rep.rs, fn_dyn): calls through every kind of pointer,
// identity and comparison, FnMut state, upcasts, drops, and the trait-object uses (size, vtable, casts) that remain.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct Loud(&'static str, Rc<Cell<u32>>);
impl Drop for Loud { fn drop(&mut self) { self.1.set(self.1.get() + 1); println!("drop {}", self.0) } }

#[inline(never)]
fn call_ref(f: &dyn Fn(u32) -> u32, x: u32) -> u32 { f(x) }
#[inline(never)]
fn call_mut(f: &mut dyn FnMut(u32) -> u32, x: u32) -> u32 { f(x) }
#[inline(never)]
fn call_generic<F: Fn(u32) -> u32 + ?Sized>(f: &F, x: u32) -> u32 { f(x) }
#[inline(never)]
fn twice(f: &dyn Fn() -> String) -> String { f() + &f() }
#[inline(never)]
fn make(k: u32) -> Rc<dyn Fn(u32) -> u32> { Rc::new(move |x| x * k) }
#[inline(never)]
fn same(a: &Rc<dyn Fn(u32) -> u32>, b: &Rc<dyn Fn(u32) -> u32>) -> bool { Rc::ptr_eq(a, b) }
#[inline(never)]
fn addr(a: &Rc<dyn Fn(u32) -> u32>) -> usize { Rc::as_ptr(a) as *const () as usize }
#[inline(never)]
fn upcast<'a>(f: &'a mut dyn Fn(u32) -> u32) -> &'a mut dyn FnMut(u32) -> u32 { f }
fn plain(x: u32) -> u32 { x + 1000 }
struct Holder { f: Box<dyn Fn(&str) -> usize>, g: Option<Rc<dyn Fn() -> Result<u8, String>>> }
struct Tail<F: ?Sized> { tag: u8, f: F }

fn main() {
    // captures: none, one (kept as the value itself), several
    let none = || 7u32;
    let k = 3u32;
    let one = move |x: u32| x + k;
    let (a, b) = (2u32, String::from("s"));
    let many = move |x: u32| x * a + b.len() as u32;
    let fs: Vec<&dyn Fn(u32) -> u32> = vec![&one, &many, &plain];
    println!("{} {:?}", call_ref(&|_| none(), 0), fs.iter().map(|f| call_ref(*f, 5)).collect::<Vec<_>>());
    println!("{} {}", call_generic(&one, 1), call_generic::<dyn Fn(u32) -> u32>(&many, 1));
    let s = String::from("ab");
    println!("{}", twice(&|| s.clone()));
    // FnMut state through &mut dyn FnMut, Box<dyn FnMut>, RefCell<Box<dyn FnMut>>, Rc<RefCell<dyn FnMut>>
    let mut total = 0u32;
    let mut add = |x: u32| { total += x; total };
    println!("{} {}", call_mut(&mut add, 2), call_mut(&mut add, 3));
    println!("{total}");
    let mut n = 0u32;
    let mut bx: Box<dyn FnMut(u32) -> u32> = Box::new(move |x| { n += x; n });
    println!("{} {}", bx(1), bx(10));
    let cell: RefCell<Box<dyn FnMut(u32) -> u32>> = RefCell::new(Box::new({ let mut c = 0; move |x| { c += x * 2; c } }));
    let c1 = (cell.borrow_mut())(1);
    let c2 = (cell.borrow_mut())(1);
    println!("{c1} {c2}");
    let shared: Rc<RefCell<dyn FnMut(u32) -> u32>> = Rc::new(RefCell::new({ let mut c = 100; move |x| { c -= x; c } }));
    let shared2 = shared.clone();
    let s1 = (shared.borrow_mut())(1);
    let s2 = (shared2.borrow_mut())(2);
    println!("{s1} {s2}");
    // Rc<dyn Fn>: clones call the same closure; identity and addresses
    let f = make(4);
    let g = f.clone();
    let h = make(4);
    println!("{} {} {} {} {}", f(1), g(2), same(&f, &g), same(&f, &h), addr(&f) == addr(&g));
    println!("{} {}", addr(&f) != addr(&h), addr(&f) == addr(&f.clone()));
    let r1: &dyn Fn(u32) -> u32 = &*f;
    let r2: &dyn Fn(u32) -> u32 = &*g;
    let r3: &dyn Fn(u32) -> u32 = &*h;
    println!("{} {} {}", std::ptr::eq(r1, r2), std::ptr::eq(r1, r3), std::ptr::addr_eq(r1 as *const dyn Fn(u32) -> u32, r2 as *const dyn Fn(u32) -> u32));
    println!("{} {}", std::mem::size_of_val(r1), std::mem::size_of_val(&*make(1)) == std::mem::size_of::<u32>());
    // a dyn Fn as dyn FnMut (upcast), and fn items and pointers as dyn Fn
    let mut m = move |x: u32| x + 50;
    let up = upcast(&mut m);
    println!("{}", up(1));
    let fp: fn(u32) -> u32 = plain;
    let dp: &dyn Fn(u32) -> u32 = &fp;
    println!("{} {}", dp(1), call_ref(&plain, 2));
    // in structs, Options, Vecs; Box<dyn Fn> into Rc<dyn Fn>
    let hold = Holder { f: Box::new(|s: &str| s.len()), g: Some(Rc::new(|| Err("no".into()))) };
    println!("{} {:?}", (hold.f)("four"), hold.g.as_ref().map(|g| g()));
    let boxed: Box<dyn Fn(u32) -> u32> = Box::new(move |x| x + k + 1);
    let rc: Rc<dyn Fn(u32) -> u32> = Rc::from(boxed);
    println!("{}", rc(1));
    let list: Vec<Box<dyn Fn(u32) -> u32>> = (0..3u32).map(|i| Box::new(move |x: u32| x * 10 + i) as Box<dyn Fn(u32) -> u32>).collect();
    println!("{:?}", list.iter().map(|f| f(1)).collect::<Vec<_>>());
    // a struct whose last field is the closure
    let t: Box<Tail<dyn Fn(u32) -> u32>> = Box::new(Tail { tag: 9, f: move |x: u32| x + k });
    println!("{} {}", t.tag, (t.f)(1));
    let rt: Rc<Tail<dyn Fn(u32) -> u32>> = Rc::new(Tail { tag: 8, f: |x: u32| x });
    println!("{} {}", rt.tag, (rt.f)(2));
    // drops of what closures captured: when the last pointer goes
    let count = Rc::new(Cell::new(0));
    {
        let l = Loud("captured", count.clone());
        let f: Rc<dyn Fn() -> &'static str> = Rc::new(move || l.0);
        let f2 = f.clone();
        println!("{} {}", f(), f2());
        drop(f);
        println!("after one: {}", count.get());
    }
    println!("after both: {}", count.get());
    let b2: Box<dyn Fn() -> u32> = { let l = Loud("boxed", count.clone()); Box::new(move || l.1.get()) };
    println!("{}", b2());
    drop(b2);
    // FnOnce boxes stay as they were
    let once: Box<dyn FnOnce() -> String> = Box::new(move || s + "!");
    println!("{}", once());
    // Send + Sync bounds
    let sendf: Box<dyn Fn(u32) -> u32 + Send + Sync> = Box::new(|x| x ^ 1);
    let as_plain: &dyn Fn(u32) -> u32 = &*sendf;
    println!("{} {}", sendf(2), as_plain(3));
    // raw pointers to dyn Fn (Rc::from_raw of one is not supported: the block is not found from the closure's pointer)
    let keep = make(5);
    let raw: *const dyn Fn(u32) -> u32 = Rc::as_ptr(&keep);
    let thin = raw as *const ();
    println!("{} {}", unsafe { (*raw)(2) }, thin == Rc::as_ptr(&keep.clone()) as *const ());
}
