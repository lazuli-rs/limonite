// Result<T, E> kept as the Ok value itself or a `$Err` (compiler/src/rep.rs, EnumErr): the cases where an Ok value could be
// taken for an Err, and every way code reads or writes a Result.
use std::collections::HashMap;
use std::mem::MaybeUninit;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct P { x: i32, y: i32 }

#[derive(Debug, Clone, PartialEq)]
enum Shape { Circle(Result<f64, String>), Pair(Result<u8, u8>, Result<P, ()>), Empty }

#[derive(Debug)]
struct Holder { r: Result<String, u32>, n: Result<Result<u32, u8>, i8> }

// Result in a recursive type: deciding Result<List, u8> looks at List, which holds it
#[derive(Debug)]
enum List { Cons(u32, Box<Result<List, u8>>), Nil }
#[derive(Debug)]
struct Node(Option<&'static Result<Node, u16>>);

#[inline(never)]
fn wrap<T>(t: T) -> Result<T, &'static str> { Ok(t) }
#[inline(never)]
fn unwrap_or<T: Clone>(r: &Result<T, &'static str>, d: T) -> T { match r { Ok(v) => v.clone(), Err(_) => d } }
#[inline(never)]
fn opt<T>(t: Option<T>) -> Result<Option<T>, i32> { if let Some(t) = t { Ok(Some(t)) } else { Ok(None) } }
#[inline(never)]
fn generic_ok<T, E>(t: T) -> Result<T, E> { Ok(t) }
#[inline(never)]
fn generic_err<T, E>(e: E) -> Result<T, E> { Err(e) }
#[inline(never)]
fn is_ok<T, E>(r: &Result<T, E>) -> bool { r.is_ok() }

#[inline(never)]
fn parse(s: &str) -> Result<u32, String> { s.parse::<u32>().map_err(|e| format!("{s}: {e}")) }
#[inline(never)]
fn sum(xs: &[&str]) -> Result<u32, String> { let mut t = 0; for x in xs { t += parse(x)?; } Ok(t) }
#[derive(Debug)]
struct Wrapped(String);
impl From<String> for Wrapped { fn from(s: String) -> Self { Wrapped(s) } }
#[inline(never)]
fn sum2(xs: &[&str]) -> Result<u32, Wrapped> { Ok(sum(xs)? + 1) }
#[inline(never)]
fn unit(n: i32) -> Result<(), String> { if n < 0 { Err(format!("negative {n}")) } else { Ok(()) } }
#[inline(never)]
fn units(ns: &[i32]) -> Result<usize, String> { for n in ns { unit(*n)?; } Ok(ns.len()) }
#[inline(never)]
fn big(n: u64) -> Result<u64, u64> { if n % 3 == 0 { Err(n.rotate_left(13) ^ 0x9e37_79b9_7f4a_7c15) } else { Ok(n.wrapping_mul(0x100_0000_01b3)) } }
#[inline(never)]
fn float(x: f64) -> Result<f64, f64> { if x.is_nan() { Err(x) } else { Ok(x * 2.0) } }
#[inline(never)]
fn ptr_ok(p: *const u8) -> Result<*const u8, i32> { if p.is_null() { Err(-1) } else { Ok(p) } }
#[inline(never)]
fn dyn_call(f: &dyn Fn(i32) -> Result<i32, String>, x: i32) -> Result<i32, String> { f(x).map(|v| v + 1) }

fn main() {
    // nested: Ok(Err(e)) must stay an Ok holding an Err
    let nested: Vec<Result<Result<u32, u8>, i8>> = vec![Ok(Ok(1)), Ok(Err(2)), Err(-3)];
    for r in &nested {
        match r { Ok(Ok(v)) => println!("ok ok {v}"), Ok(Err(e)) => println!("ok err {e}"), Err(e) => println!("err {e}") }
    }
    println!("{nested:?}");
    let deep: Result<Result<Result<(), u8>, u16>, u32> = Ok(Ok(Err(7)));
    println!("{deep:?} {}", matches!(deep, Ok(Ok(Err(7)))));
    // generic T instantiated with a Result
    let g: Result<Result<i32, &str>, &str> = wrap(Err("inner"));
    println!("{g:?} {}", g.is_ok());
    let g2 = wrap(wrap(5));
    println!("{g2:?} {:?}", unwrap_or(&g2, Err("d")));
    let g3: Result<Result<P, String>, String> = generic_ok(generic_err("e".to_string()));
    println!("{g3:?} {} {}", is_ok(&g3), is_ok(g3.as_ref().unwrap()));
    let g4: Result<Option<Result<u8, u8>>, i32> = opt(Some(Err(9)));
    println!("{g4:?} {:?} {:?}", opt::<Result<u8, u8>>(None), opt(Some(Ok::<u8, u8>(1))));
    // Option of Result, and Result of Option
    let os: Vec<Option<Result<P, u32>>> = vec![None, Some(Ok(P { x: 1, y: 2 })), Some(Err(3))];
    for o in &os { println!("{o:?} {}", o.as_ref().map_or(false, |r| r.is_err())); }
    let ro: Vec<Result<Option<u32>, Option<u32>>> = vec![Ok(None), Ok(Some(1)), Err(None), Err(Some(2))];
    println!("{ro:?}");
    // in other enums and structs
    let shapes = vec![Shape::Circle(Ok(1.5)), Shape::Circle(Err("bad".into())), Shape::Pair(Err(1), Ok(P { x: 3, y: 4 })), Shape::Pair(Ok(2), Err(())), Shape::Empty];
    println!("{shapes:?} {}", shapes[0] == Shape::Circle(Ok(1.5)));
    let mut h = Holder { r: Err(5), n: Ok(Err(6)) };
    println!("{h:?}");
    if let Err(e) = &mut h.r { *e += 10 }
    if let Ok(Err(e)) = &mut h.n { *e = 60 }
    println!("{h:?}");
    h.r = Ok("text".into());
    if let Ok(s) = &mut h.r { s.push_str("!") }
    println!("{h:?}");
    // a Copy Result copied, then the copy changed in place: the original must not change
    let a: Result<u32, u32> = Err(1);
    let mut b = a;
    if let Err(e) = &mut b { *e = 2 }
    let mut c: [Result<P, i32>; 3] = [Ok(P { x: 0, y: 0 }), Err(4), Ok(P { x: 1, y: 1 })];
    let d = c;
    if let Err(e) = &mut c[1] { *e = 40 }
    if let Ok(p) = &mut c[0] { p.x = 100 }
    println!("{a:?} {b:?} {c:?} {d:?}");
    // recursive types
    let l = List::Cons(1, Box::new(Ok(List::Cons(2, Box::new(Err(3))))));
    println!("{l:?} {:?}", List::Nil);
    static LEAF: Result<Node, u16> = Err(4);
    static ROOT: Result<Node, u16> = Ok(Node(Some(&LEAF)));
    println!("{ROOT:?}");
    // constants
    const CS: [Result<u8, i16>; 3] = [Ok(1), Err(-2), Ok(3)];
    const NC: Result<Result<u8, u8>, u8> = Ok(Err(1));
    println!("{CS:?} {NC:?}");
    // ?, From, collect, unit Ok
    println!("{:?} {:?} {:?}", sum(&["1", "2", "3"]), sum(&["1", "x"]), sum2(&["4", "y"]));
    println!("{:?} {:?}", units(&[1, 2]), units(&[1, -2, 3]));
    let col: Result<Vec<u32>, String> = ["5", "6"].iter().map(|s| parse(s)).collect();
    let col2: Result<Vec<u32>, String> = ["5", "z", "w"].iter().map(|s| parse(s)).collect();
    println!("{col:?} {col2:?}");
    let col3: Vec<Result<u32, String>> = ["7", "q"].iter().map(|s| parse(s)).collect();
    println!("{col3:?}");
    // 64-bit and float payloads
    let mut acc = 0u64;
    for i in 0..10u64 { match big(i) { Ok(v) => acc ^= v, Err(e) => acc = acc.wrapping_add(e) } }
    println!("{acc} {:?} {:?}", big(3), big(4));
    println!("{:?} {:?}", float(1.25), float(f64::NAN).is_err());
    // a raw pointer may be any JS value: the class form
    let byte = 7u8;
    println!("{} {:?}", ptr_ok(&byte).map(|p| unsafe { *p }).unwrap_or(0), ptr_ok(std::ptr::null()).err());
    // comparisons, ordering, hashing, cloning
    let mut rs: Vec<Result<P, u8>> = vec![Err(2), Ok(P { x: 2, y: 0 }), Err(1), Ok(P { x: 1, y: 5 })];
    rs.sort();
    println!("{rs:?} {}", Ok::<u8, u8>(1) < Err(0));
    let mut m: HashMap<Result<u32, String>, u32> = HashMap::new();
    m.insert(Ok(1), 10); m.insert(Err("a".into()), 20); *m.entry(Ok(1)).or_default() += 1;
    let mut kv: Vec<_> = m.iter().collect(); kv.sort();
    println!("{kv:?}");
    let cl = rs.clone();
    println!("{}", cl == rs);
    // through pointers: ptr::read/write, swap, replace, MaybeUninit, casts that come back
    let mut x: Result<String, u32> = Ok("one".into());
    let mut y: Result<String, u32> = Err(2);
    std::mem::swap(&mut x, &mut y);
    let old = std::mem::replace(&mut x, Ok("three".into()));
    println!("{x:?} {y:?} {old:?}");
    let mut slot: MaybeUninit<Result<P, i32>> = MaybeUninit::uninit();
    unsafe { slot.as_mut_ptr().write(Err(-9)); }
    let v = unsafe { slot.assume_init() };
    let mut slot2: MaybeUninit<Result<P, i32>> = MaybeUninit::uninit();
    slot2.write(Ok(P { x: 5, y: 6 }));
    println!("{v:?} {:?}", unsafe { slot2.assume_init_ref() });
    let mut buf: Vec<Result<u32, String>> = Vec::with_capacity(4);
    unsafe {
        let p = buf.as_mut_ptr();
        p.write(Ok(1)); p.add(1).write(Err("two".into())); p.add(2).write(Ok(3));
        buf.set_len(3);
        let q = p.add(1) as *mut u8 as *mut Result<u32, String>;
        if let Err(s) = &mut *q { s.push('!') }
        let r = std::ptr::read(p.add(2));
        println!("{buf:?} {r:?}");
    }
    let rr: Result<&u32, &str> = Ok(&5);
    let t: Result<&u32, &str> = unsafe { std::mem::transmute::<Result<&u32, &str>, Result<&u32, &str>>(rr) };
    let raw = &t as *const Result<&u32, &str> as *const MaybeUninit<Result<&u32, &str>>;
    println!("{:?}", unsafe { (*raw).assume_init_read() });
    // Results crossing dyn calls and closures
    let f = |x: i32| if x > 0 { Ok(x * 10) } else { Err(format!("bad {x}")) };
    println!("{:?} {:?}", dyn_call(&f, 2), dyn_call(&f, -1));
    let fs: Vec<Box<dyn Fn() -> Result<Result<u8, u8>, u8>>> = vec![Box::new(|| Ok(Err(1))), Box::new(|| Err(2)), Box::new(|| Ok(Ok(3)))];
    for f in &fs { println!("{:?}", f()); }
    // Option<&Result>, Result<&Result>
    let inner: Result<u8, u8> = Err(8);
    let refs: Option<&Result<u8, u8>> = Some(&inner);
    let rref: Result<&Result<u8, u8>, ()> = Ok(&inner);
    println!("{refs:?} {rref:?} {:?}", rref.map(|r| r.is_err()));
}
