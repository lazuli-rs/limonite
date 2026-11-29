// T09 (docs/TORTURE.md): Option<&T>, Option<&mut T>, Option<Box<T>>, Option<NonNull<T>>, Option<NonZero*>, Option<fn()> and Option<&[T]>: size_of, transmute to and from pointers and integers (also in arrays), and as_mut/as_deref_mut/map/and_then chains, take/replace/insert/get_or_insert_with
use std::mem::{self, size_of};
use std::num::{NonZeroI32, NonZeroU8, NonZeroU32, NonZeroU64, NonZeroUsize};
use std::ptr::{self, NonNull};

#[derive(Debug, Clone, PartialEq)]
struct Node {
    val: i32,
    next: Option<Box<Node>>,
}

#[derive(Debug, Clone, Copy)]
struct Small {
    a: u8,
    b: Option<NonZeroU8>,
}

trait Speak {
    fn speak(&self) -> String;
}
impl Speak for i32 {
    fn speak(&self) -> String {
        format!("i32 {self}")
    }
}

fn hello() -> u32 {
    7
}

fn sizes() {
    println!("-- size_of");
    println!("Option<&u32> {}", size_of::<Option<&u32>>());
    println!("Option<&mut u64> {}", size_of::<Option<&mut u64>>());
    println!("Option<Box<Node>> {}", size_of::<Option<Box<Node>>>());
    println!("Option<NonNull<u8>> {}", size_of::<Option<NonNull<u8>>>());
    println!("Option<NonZeroU8> {}", size_of::<Option<NonZeroU8>>());
    println!("Option<NonZeroU32> {}", size_of::<Option<NonZeroU32>>());
    println!("Option<NonZeroU64> {}", size_of::<Option<NonZeroU64>>());
    println!("Option<Option<NonZeroU8>> {}", size_of::<Option<Option<NonZeroU8>>>());
    println!("Option<&[u8]> {}", size_of::<Option<&[u8]>>());
    println!("Option<&str> {}", size_of::<Option<&str>>());
    println!("Option<Box<[u16]>> {}", size_of::<Option<Box<[u16]>>>());
    println!("Option<&dyn Speak> {}", size_of::<Option<&dyn Speak>>());
    println!("Option<Box<dyn Speak>> {}", size_of::<Option<Box<dyn Speak>>>());
    println!("Option<fn() -> u32> {}", size_of::<Option<fn() -> u32>>());
    println!("Option<Vec<u8>> {}", size_of::<Option<Vec<u8>>>());
    println!("Option<String> {}", size_of::<Option<String>>());
    println!("Small {} Option<Small> {}", size_of::<Small>(), size_of::<Option<Small>>());
    println!("Node {}", size_of::<Node>());
    println!("[Option<NonZeroU8>; 4] {}", size_of::<[Option<NonZeroU8>; 4]>());
}

fn refs() {
    println!("-- Option<&T> <-> pointers");
    let x = 41u32;
    let y = [1u64, 2, 3];
    let some: Option<&u32> = Some(&x);
    let none: Option<&u32> = None;
    let ps: *const u32 = unsafe { mem::transmute(some) };
    let pn: *const u32 = unsafe { mem::transmute(none) };
    println!("some -> ptr: null {} eq {} deref {}", ps.is_null(), ptr::eq(ps, &x), unsafe { *ps });
    println!("none -> ptr: null {}", pn.is_null());
    let back: Option<&u32> = unsafe { mem::transmute(ps) };
    let backn: Option<&u32> = unsafe { mem::transmute(ptr::null::<u32>()) };
    println!("back {:?} {:?}", back, backn);
    let opt_elem: Option<&u64> = y.get(2);
    let pe: *const u64 = unsafe { mem::transmute(opt_elem) };
    println!("elem ptr eq {} read {}", ptr::eq(pe, &y[2]), unsafe { *pe });
    let missing: *const u64 = unsafe { mem::transmute(y.get(3)) };
    println!("missing null {}", missing.is_null());
    // as_ref on raw pointers is the same conversion the other way
    let r = unsafe { ps.as_ref() };
    let rn = unsafe { pn.as_ref() };
    println!("as_ref {:?} {:?}", r, rn);
    // Option<&mut T> to *mut T, written through
    let mut z = 10i64;
    let om: Option<&mut i64> = Some(&mut z);
    let pm: *mut i64 = unsafe { mem::transmute(om) };
    unsafe { *pm += 5 };
    println!("z {z}");
    // an array of options as an array of pointers
    let vals = [5i32, 6, 7];
    let arr: [Option<&i32>; 4] = [Some(&vals[0]), None, Some(&vals[2]), Some(&vals[1])];
    let ptrs: [*const i32; 4] = unsafe { mem::transmute(arr) };
    let desc: Vec<String> = ptrs.iter().map(|p| if p.is_null() { "null".to_string() } else { unsafe { (**p).to_string() } }).collect();
    println!("ptrs {:?}", desc);
    let back: [Option<&i32>; 4] = unsafe { mem::transmute(ptrs) };
    println!("back {:?}", back);
    // NonNull
    let nn = NonNull::from(&x);
    let onn: Option<NonNull<u32>> = Some(nn);
    let raw: *mut u32 = unsafe { mem::transmute(onn) };
    println!("NonNull eq {} new(null) {:?}", ptr::eq(raw, &x), NonNull::new(ptr::null_mut::<u32>()).is_none());
    let onn2 = NonNull::new(raw);
    println!("NonNull read {}", unsafe { *onn2.unwrap().as_ptr() });
    // fat pointers
    let s: &[u8] = b"abc";
    let os: Option<&[u8]> = Some(s);
    let fat: *const [u8] = unsafe { mem::transmute(os) };
    println!("fat len {} eq {}", fat.len(), ptr::eq(fat, s));
    let d: &dyn Speak = &3i32;
    let od: Option<&dyn Speak> = Some(d);
    let odp: *const dyn Speak = unsafe { mem::transmute(od) };
    println!("dyn {}", unsafe { (*odp).speak() });
    // function pointers
    let of: Option<fn() -> u32> = Some(hello);
    let fp: fn() -> u32 = unsafe { mem::transmute(of) };
    println!("fn {} {:?}", fp(), of.map(|f| f() * 2));
}

fn boxes() {
    println!("-- Option<Box<T>> <-> pointers");
    let b = Some(Box::new(Node { val: 1, next: None }));
    let p: *mut Node = unsafe { mem::transmute(b) };
    unsafe {
        (*p).val = 100;
        (*p).next = Some(Box::new(Node { val: 200, next: None }));
    }
    let b: Option<Box<Node>> = unsafe { mem::transmute(p) };
    println!("{:?}", b);
    let none: Option<Box<Node>> = None;
    let pn: *mut Node = unsafe { mem::transmute(none) };
    println!("none null {}", pn.is_null());
    let none2: Option<Box<Node>> = unsafe { mem::transmute(pn) };
    println!("{:?}", none2);
    // Box::into_raw and back through the Option
    let raw = Box::into_raw(Box::new(Node { val: 3, next: b }));
    let ob: Option<Box<Node>> = unsafe { mem::transmute(raw) };
    let n = ob.unwrap();
    println!("{} {}", n.val, n.next.as_ref().map_or(0, |m| m.val));
    // a boxed slice and a boxed dyn
    let bs: Option<Box<[u16]>> = Some(vec![1u16, 2, 3].into_boxed_slice());
    let fat: *mut [u16] = unsafe { mem::transmute(bs) };
    unsafe { (*fat)[1] = 20 };
    let bs: Option<Box<[u16]>> = unsafe { mem::transmute(fat) };
    println!("boxed slice {:?}", bs);
    let bd: Option<Box<dyn Speak>> = Some(Box::new(9i32));
    let dp: *mut dyn Speak = unsafe { mem::transmute(bd) };
    let bd: Option<Box<dyn Speak>> = unsafe { mem::transmute(dp) };
    println!("boxed dyn {}", bd.map(|d| d.speak()).unwrap());
}

fn nonzero() {
    println!("-- Option<NonZero*> <-> integers");
    for v in [0u8, 1, 7, 127, 128, 200, 255] {
        let o: Option<NonZeroU8> = unsafe { mem::transmute(v) };
        let back: u8 = unsafe { mem::transmute(o) };
        println!("{v} -> {:?} -> {back} (new {:?})", o, NonZeroU8::new(v));
    }
    for v in [0u32, 1, u32::MAX, 0x8000_0000] {
        let o: Option<NonZeroU32> = unsafe { mem::transmute(v) };
        println!("{v} -> {:?} map {:?}", o, o.map(|n| n.get().wrapping_add(1)));
    }
    for v in [0u64, 1, u64::MAX] {
        let o: Option<NonZeroU64> = unsafe { mem::transmute(v) };
        let back: u64 = unsafe { mem::transmute(o) };
        println!("{v} -> {:?} -> {back}", o);
    }
    for v in [0i32, -1, i32::MIN] {
        let o: Option<NonZeroI32> = unsafe { mem::transmute(v) };
        println!("{v} -> {:?} abs {:?}", o, o.map(|n| n.unsigned_abs()));
    }
    let n: Option<NonZeroUsize> = NonZeroUsize::new(usize::MAX);
    println!("usize {:?} as usize {}", n, unsafe { mem::transmute::<Option<NonZeroUsize>, usize>(n) });
    let arr: [Option<NonZeroU8>; 4] = [NonZeroU8::new(1), None, NonZeroU8::new(0xff), NonZeroU8::new(0x10)];
    let bytes: [u8; 4] = unsafe { mem::transmute(arr) };
    let word: u32 = unsafe { mem::transmute(arr) };
    println!("array {:?} bytes {:?} word {:#010x}", arr, bytes, word);
    let back: [Option<NonZeroU8>; 4] = unsafe { mem::transmute(0x0000_2a00u32) };
    println!("from word {:?}", back);
    let s = Small { a: 5, b: NonZeroU8::new(6) };
    let raw: [u8; 2] = unsafe { mem::transmute(s) };
    let s2: Small = unsafe { mem::transmute([9u8, 0]) };
    println!("Small {:?} {:?} {:?}", raw, s2, s2.b.is_none());
    let mut on = NonZeroU8::new(250);
    for _ in 0..7 {
        if let Some(n) = on.as_mut() {
            on = n.checked_add(1);
        }
    }
    println!("checked_add chain {:?}", on);
    let mut ov = [NonZeroU32::new(3), None, NonZeroU32::new(5)];
    for o in ov.iter_mut() {
        if let Some(n) = o.as_mut() {
            *n = n.saturating_mul(NonZeroU32::new(1 << 30).unwrap());
        } else {
            *o = NonZeroU32::new(1);
        }
    }
    println!("in place {:?}", ov);
}

fn chains() {
    println!("-- as_mut chains");
    let mut list: Option<Box<Node>> = Some(Box::new(Node { val: 1, next: Some(Box::new(Node { val: 2, next: Some(Box::new(Node { val: 3, next: None })) })) }));
    if let Some(v) = list.as_mut().map(|n| &mut n.val) {
        *v += 10;
    }
    if let Some(v) = list.as_mut().and_then(|n| n.next.as_mut()).map(|n| &mut n.val) {
        *v *= 100;
    }
    let third = list.as_mut().and_then(|n| n.next.as_mut()).and_then(|n| n.next.as_mut());
    if let Some(t) = third {
        t.val = -3;
        t.next = Some(Box::new(Node { val: 4, next: None }));
    }
    let fifth = list.as_mut().and_then(|n| n.next.as_mut()).and_then(|n| n.next.as_mut()).and_then(|n| n.next.as_mut()).and_then(|n| n.next.as_mut());
    println!("fifth is_none {}", fifth.is_none());
    println!("{:?}", list);
    // as_deref_mut and as_deref
    if let Some(n) = list.as_deref_mut() {
        n.val -= 1;
    }
    println!("as_deref {:?}", list.as_deref().map(|n| n.val));
    // Option<&mut Box<Node>> stored and used later
    let mut slot: Option<&mut Box<Node>> = list.as_mut();
    if let Some(b) = slot.as_mut() {
        b.val = 1000;
    }
    if let Some(b) = slot.take() {
        b.next.as_mut().unwrap().val = 2000;
    }
    println!("slot taken {} {:?}", slot.is_none(), list.as_ref().map(|n| (n.val, n.next.as_ref().unwrap().val)));
    // take, replace, insert, get_or_insert_with on boxed options
    let mut tail = list.as_mut().unwrap().next.as_mut().unwrap().next.take();
    println!("took tail {:?}", tail.as_ref().map(|n| n.val));
    let old = tail.replace(Box::new(Node { val: 9, next: None }));
    println!("replaced, old {:?}", old.map(|n| (n.val, n.next.map(|m| m.val))));
    let ins = tail.insert(Box::new(Node { val: 10, next: None }));
    ins.val += 1;
    println!("inserted {:?}", tail.as_ref().map(|n| n.val));
    let mut empty: Option<Box<Node>> = None;
    let g = empty.get_or_insert_with(|| Box::new(Node { val: 50, next: None }));
    g.val += 1;
    let g2 = empty.get_or_insert_with(|| Box::new(Node { val: 60, next: None }));
    g2.val += 1;
    println!("get_or_insert_with {:?}", empty.as_ref().map(|n| n.val));
    // Option<&u32> chains: copied, cloned, filter, zip, xor, or
    let data = [10u32, 20, 30];
    let a = data.get(1);
    let b: Option<&u32> = data.get(7);
    println!("{:?} {:?} {:?} {:?} {:?} {:?}", a.copied(), b.cloned(), a.filter(|v| **v > 15), a.zip(data.first()), a.xor(b), b.or(data.last()));
    let mut refs: Vec<Option<&u32>> = data.iter().map(Some).collect();
    refs.insert(1, None);
    refs.swap(0, 3);
    println!("refs {:?} flatten {:?}", refs, refs.iter().flatten().collect::<Vec<_>>());
    // Option<&mut T> over a local scalar and a field
    let mut counter = 0u64;
    let mut oc = Some(&mut counter);
    for _ in 0..3 {
        if let Some(c) = oc.as_deref_mut() {
            *c += 1 << 40;
        }
    }
    drop(oc);
    let mut node = Node { val: 0, next: None };
    let mut ov = Some(&mut node.val);
    if let Some(v) = ov.as_mut() {
        **v = 77;
    }
    let ov2 = ov.map(|v| {
        *v += 1;
        v
    });
    println!("counter {counter} ov2 some {} node {:?}", ov2.is_some(), node);
}

fn main() {
    sizes();
    refs();
    boxes();
    nonzero();
    chains();
}
