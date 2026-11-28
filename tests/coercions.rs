// Arc/Rc to dyn, slice::from_ref, a struct read as one number, and names that are JS keywords.
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

trait Shape { fn area(&self) -> f64; fn name(&self) -> String { "shape".into() } }
struct Sq(f64);
struct Circle { r: f64 }
impl Shape for Sq { fn area(&self) -> f64 { self.0 * self.0 } fn name(&self) -> String { format!("sq{}", self.0) } }
impl Shape for Circle { fn area(&self) -> f64 { 3.0 * self.r * self.r } }

#[derive(Debug, Clone, Copy, PartialEq)]
struct Range { start: u8, end: u8 }

// short strings kept inside the struct's own bytes, read back as one u64 (the way semver does it)
#[repr(C)] #[derive(Clone, Copy)]
struct Inline { head: [u8; 4], tail: [u8; 4] }
impl Inline {
    fn new(s: &str) -> Inline { let mut b = [0u8; 8]; b[..s.len()].copy_from_slice(s.as_bytes()); unsafe { std::mem::transmute(b) } }
    fn len(&self) -> usize { let w = unsafe { std::ptr::read((self as *const Self).cast::<u64>()) }; 8 - (w.leading_zeros() / 8) as usize }
}

#[derive(Debug)]
enum Token { Class { class: u32, function: String }, Var { let_: bool, new: i8 } }

// the first field read through a cast pointer to the whole struct, and back (the way anyhow finds its vtable)
struct VTable { describe: fn(&Header) -> String }
#[repr(C)] struct Header { vt: &'static VTable, code: u32 }
static VT: VTable = VTable { describe: |h| format!("code {}", h.code) };
fn vtable_of(p: *const Header) -> &'static VTable { unsafe { *(p as *const &'static VTable) } }
fn code_of(p: *mut Header) -> *mut u32 { unsafe { (p as *mut &'static VTable).add(1) as *mut u32 } }

fn total(v: &[Arc<dyn Shape>]) -> f64 { v.iter().map(|s| s.area()).sum() }

fn main() {
    let shapes: Vec<Arc<dyn Shape>> = vec![Arc::new(Sq(2.0)), Arc::new(Circle { r: 1.0 }), Arc::new(Sq(0.5))];
    let again = shapes[0].clone();
    println!("{} {} {}", total(&shapes), again.name(), Arc::strong_count(&again));
    let names: Vec<String> = shapes.iter().map(|s| s.name()).collect();
    println!("{names:?}");

    let cell: Rc<RefCell<dyn Shape>> = Rc::new(RefCell::new(Circle { r: 2.0 }));
    println!("{}", cell.borrow().area());
    let boxed: Box<dyn Shape> = Box::new(Sq(3.0));
    let arc: Arc<dyn Shape> = Arc::from(boxed);
    println!("{}", arc.area());

    let r = Range { start: b'a', end: b'f' };
    let one: &[Range] = std::slice::from_ref(&r);
    println!("{:?} {}", one, one.len());
    let two = [r, Range { start: 1, end: 2 }];
    let either: &[Range] = if one.len() > 5 { one } else { &two[..] };
    println!("{:?}", either.iter().map(|x| x.end - x.start).collect::<Vec<_>>());

    for s in ["", "a", "abc", "abcdefg", "abcdefgh"] { print!("{} ", Inline::new(s).len()) }
    println!();

    let t = [Token::Class { class: 7, function: "f".into() }, Token::Var { let_: true, new: -1 }];
    println!("{t:?}");

    let mut h = Header { vt: &VT, code: 42 };
    let p: *mut Header = &mut h;
    println!("{}", (vtable_of(p).describe)(&h));
    let first = p as *mut &'static VTable;
    let back = first as *mut Header;
    println!("{}", unsafe { (*back).code });
    let _ = code_of;

    // TypeId comparisons and downcasts (TypeId is a few pointer-sized pieces of a hash)
    use std::any::{Any, TypeId};
    let things: Vec<Box<dyn Any>> = vec![Box::new(5u32), Box::new(String::from("s")), Box::new(Sq(1.0)), Box::new([0u8; 3])];
    for t in &things { print!("{} {} {:?} | ", t.is::<u32>(), t.is::<String>(), t.downcast_ref::<[u8; 3]>()) }
    println!("{} {}", TypeId::of::<u32>() == TypeId::of::<u32>(), TypeId::of::<u32>() == TypeId::of::<i32>());
}
