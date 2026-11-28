// Closures: captures by reference, by mutable reference and by move; returned, boxed, stored, recursive, generic.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

fn adder(n: i32) -> impl Fn(i32) -> i32 { move |x| x + n }
fn counter() -> impl FnMut() -> u32 { let mut c = 0; move || { c += 1; c } }
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C { move |x| g(f(x)) }
fn boxed(k: &str) -> Box<dyn Fn(&str) -> String + '_> { Box::new(move |s| format!("{k}:{s}")) }
fn twice<F: FnMut()>(mut f: F) { f(); f(); }
fn consume<F: FnOnce() -> String>(f: F) -> String { f() }
fn apply_n(f: &dyn Fn(u64) -> u64, n: usize, x: u64) -> u64 { (0..n).fold(x, |a, _| f(a)) }

struct Button<F: Fn(u32) -> u32> { name: &'static str, on: F }
impl<F: Fn(u32) -> u32> Button<F> { fn press(&self, x: u32) -> String { format!("{} {}", self.name, (self.on)(x)) } }

struct Bus { subs: Vec<Box<dyn FnMut(&str)>> }
impl Bus {
    fn emit(&mut self, m: &str) { for s in self.subs.iter_mut() { s(m) } }
}

// a closure that calls itself through a reference to itself
fn fib_memo(n: u64) -> u64 {
    fn go(n: u64, memo: &mut HashMap<u64, u64>, f: &dyn Fn(u64, &mut HashMap<u64, u64>) -> u64) -> u64 { f(n, memo) }
    let f = |n: u64, memo: &mut HashMap<u64, u64>| -> u64 { if n < 2 { n } else { 0 } };
    let mut memo = HashMap::new();
    let mut a = (0u64, 1u64);
    for _ in 0..n { a = (a.1, a.0 + a.1); memo.insert(a.0, a.1); }
    go(1, &mut memo, &f) + a.0
}

struct Y<'a> { f: &'a dyn Fn(&Y, u32) -> u32 }
fn fact(n: u32) -> u32 {
    let y = Y { f: &|me: &Y, n: u32| if n == 0 { 1 } else { n * (me.f)(me, n - 1) } };
    (y.f)(&y, n)
}

fn main() {
    // returned closures, each with its own captured state
    let (a5, a7) = (adder(5), adder(7));
    println!("{} {}", a5(1), a7(1));
    let (mut c1, mut c2) = (counter(), counter());
    println!("{} {} {} {}", c1(), c1(), c2(), c1());
    let h = compose(|x: i32| x * 3, |y: i32| format!("<{y}>"));
    println!("{}", h(14));
    let k = String::from("key");
    println!("{}", boxed(&k)("v"));

    // capture by mutable reference: the variable itself changes
    let mut total = 0;
    twice(|| total += 10);
    let mut log = vec![];
    twice(|| log.push(total));
    println!("{total} {log:?}");

    // FnOnce moves its capture out
    let s = String::from("moved");
    println!("{}", consume(move || s + "!"));

    // closures stored in structs, vectors and maps
    let b = Button { name: "inc", on: |x| x + 1 };
    let factor = 3;
    let c = Button { name: "mul", on: move |x| x * factor };
    println!("{} / {}", b.press(1), c.press(5));
    let ops: Vec<(&str, Box<dyn Fn(i64, i64) -> i64>)> = vec![("+", Box::new(|a, b| a + b)), ("-", Box::new(|a, b| a - b)), ("max", Box::new(|a: i64, b| a.max(b)))];
    println!("{}", ops.iter().map(|(n, f)| format!("{n}={}", f(9, 4))).collect::<Vec<_>>().join(" "));
    let mut table: HashMap<&str, fn(f64) -> f64> = HashMap::new();
    table.insert("sqrt", f64::sqrt);
    table.insert("neg", |x| -x);
    println!("{} {}", table["sqrt"](16.0), table["neg"](2.5));

    // subscribers that share state through Rc<RefCell> and Rc<Cell>
    let seen = Rc::new(RefCell::new(Vec::<String>::new()));
    let hits = Rc::new(Cell::new(0));
    let mut bus = Bus { subs: vec![] };
    { let seen = seen.clone(); bus.subs.push(Box::new(move |m| seen.borrow_mut().push(m.to_uppercase()))); }
    { let hits = hits.clone(); bus.subs.push(Box::new(move |_| hits.set(hits.get() + 1))); }
    let mut last = String::new();
    bus.emit("a"); bus.emit("bc");
    bus.subs.push(Box::new(move |m| { last = m.repeat(2); println!("last {last}"); }));
    bus.emit("d");
    println!("{:?} {} {}", seen.borrow(), hits.get(), Rc::strong_count(&seen));
    drop(bus);
    println!("{}", Rc::strong_count(&seen));

    // closures through dyn references, iterator adapters and sort keys
    println!("{}", apply_n(&|x| x * 2 + 1, 10, 1));
    let mut words = vec!["pear", "fig", "banana", "kiwi", "apple"];
    let by = |w: &&str| (w.len(), w.chars().rev().collect::<String>());
    words.sort_by_key(by);
    println!("{words:?}");
    let threshold = 4;
    let long: Vec<_> = words.iter().filter(|w| w.len() > threshold).map(|w| w.len()).collect();
    println!("{long:?}");
    let mut acc = 0u32;
    (1..=5).for_each(|i| acc += i * i);
    println!("{acc}");

    // recursion through closures
    println!("{} {}", fact(10), fib_memo(30));

    // a closure capturing another closure, and one that returns a closure
    let base = adder(100);
    let wrapped = |x| base(x) * 2;
    let make = |m: i32| move |x: i32| x * m;
    println!("{} {}", wrapped(1), make(6)(7));

    // closures that capture only some fields of a struct (disjoint capture)
    struct P { x: i32, y: String }
    let mut p = P { x: 1, y: "y".into() };
    let mut bump = || p.x += 1;
    bump(); bump();
    let ylen = p.y.len();
    println!("{} {}", p.x, ylen);
}
