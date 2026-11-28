// Enums whose variants JS tells apart by the value alone (rep.rs EnumAny): each variant is its value, a variant without
// one is null or its discriminant number. Built, matched, copied, changed in place, through pointers, in constants,
// arrays, collections and other enums; and the shapes that stay classes (two variants with numbers, a raw pointer).
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Debug;
use std::mem::MaybeUninit;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Point { x: i32, y: i32 }

// an object, a bool, a number
#[derive(Debug, Clone)]
enum Mixed { Tx(Rc<RefCell<Vec<u32>>>), Bool(bool), Num(u32) }

// two without a value (numbers) and an object
#[derive(Debug, Clone, PartialEq)]
enum Lane { False, True, Node(Box<Point>) }

// null, a trait object, an object: lazuli_signals' Disposal with a Vec
enum Disposal { None, One(Rc<dyn Fn() -> u32>), Many(Vec<Rc<dyn Fn() -> u32>>) }

// a struct by value and a trait object
enum WriteArg { Value(Point), Update(Box<dyn Fn(Point) -> Point>) }

// Copy, holding an aggregate it owns: copies are copies
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape { P(Point), Big(u64), F(f64), Nothing }

// an enum inside one
#[derive(Debug, Clone, PartialEq)]
enum Inner { X(u32), Y(String) }
#[derive(Debug, Clone, PartialEq)]
enum Outer { A(Inner), B(bool), C }

// recursive, through a Box
#[derive(Debug)]
enum Tree { Leaf(u32), Node(Box<(Tree, Tree)>) }

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key { Id(u32), Name(String), Anon }

#[derive(Debug, Clone, PartialEq)]
enum Either<L, R> { Left(L), Right(R) }

// stays a class: two variants hold numbers
#[derive(Debug, Clone, Copy, PartialEq)]
enum TwoNums { A(u32), B(u32) }

// stays a class: a raw pointer may be any JS value
#[derive(Debug, Clone, Copy)]
enum WithRaw { P(*const u8), N(bool) }

static LANES: [Lane; 2] = [Lane::True, Lane::False];
const SHAPES: [Shape; 4] = [Shape::P(Point { x: 1, y: 2 }), Shape::Big(1 << 40), Shape::F(-0.5), Shape::Nothing];
static OUTER: Outer = Outer::A(Inner::X(7));

fn sum(t: &Tree) -> u32 { match t { Tree::Leaf(n) => *n, Tree::Node(b) => sum(&b.0) + sum(&b.1) } }
fn depth(t: &Tree) -> u32 { match t { Tree::Leaf(_) => 1, Tree::Node(b) => 1 + depth(&b.0).max(depth(&b.1)) } }
fn build(n: u32) -> Tree { if n == 0 { Tree::Leaf(1) } else { Tree::Node(Box::new((build(n - 1), Tree::Leaf(n)))) } }

fn describe(m: &Mixed) -> String {
    match m { Mixed::Tx(v) => format!("tx{:?}", v.borrow()), Mixed::Bool(b) => format!("bool {b}"), Mixed::Num(n) => format!("num {n}") }
}
fn run(d: &Disposal) -> u32 {
    match d { Disposal::None => 0, Disposal::One(f) => f(), Disposal::Many(v) => v.iter().map(|f| f()).sum() }
}
fn add(d: &mut Disposal, f: Rc<dyn Fn() -> u32>) {
    match d {
        Disposal::None => *d = Disposal::One(f),
        Disposal::One(g) => { let g = g.clone(); *d = Disposal::Many(vec![g, f]) }
        Disposal::Many(v) => v.push(f),
    }
}
fn apply(p: Point, w: WriteArg) -> Point { match w { WriteArg::Value(q) => q, WriteArg::Update(f) => f(p) } }
fn bump(s: &mut Shape) {
    match s { Shape::P(p) => { p.x += 10 } Shape::Big(n) => *n += 1, Shape::F(f) => *f *= 2.0, Shape::Nothing => *s = Shape::F(1.0) }
}
fn show<T: Debug>(label: &str, x: T) { println!("{label}: {x:?}") }
#[inline(never)]
fn pick(i: u32) -> Outer { match i % 4 { 0 => Outer::A(Inner::X(i)), 1 => Outer::A(Inner::Y(format!("s{i}"))), 2 => Outer::B(i % 3 == 0), _ => Outer::C } }

fn main() {
    // Mixed
    let shared = Rc::new(RefCell::new(vec![1, 2]));
    let ms = vec![Mixed::Tx(shared.clone()), Mixed::Bool(true), Mixed::Num(0), Mixed::Bool(false), Mixed::Num(42)];
    for m in &ms { println!("{}", describe(m)) }
    shared.borrow_mut().push(3);
    println!("{}", describe(&ms[0].clone()));
    let tags: Vec<u8> = ms.iter().map(|m| match m { Mixed::Tx(_) => 0, Mixed::Bool(_) => 1, Mixed::Num(_) => 2 }).collect();
    show("tags", tags);
    show("same discriminant", std::mem::discriminant(&ms[1]) == std::mem::discriminant(&ms[3]));
    show("other discriminant", std::mem::discriminant(&ms[1]) == std::mem::discriminant(&ms[2]));
    let mut m = Mixed::Num(5);
    if let Mixed::Num(n) = &mut m { *n += 1 }
    show("num in place", &m);
    m = Mixed::Bool(false);
    if let Mixed::Bool(b) = &mut m { *b = !*b }
    show("bool in place", &m);
    let old = std::mem::replace(&mut m, Mixed::Tx(shared.clone()));
    show("replaced", (&old, &m));
    show("Option<Mixed>", (Some(Mixed::Num(1)), None::<Mixed>, Some(Mixed::Bool(false)).is_some()));

    // Lane
    let lanes = vec![Lane::False, Lane::True, Lane::Node(Box::new(Point { x: 3, y: 4 })), Lane::True];
    show("lanes", &lanes);
    show("statics", (&LANES, LANES[0] == Lane::True));
    let n = lanes.iter().filter(|l| matches!(l, Lane::True)).count();
    show("true lanes", n);
    let mut l = lanes[2].clone();
    if let Lane::Node(p) = &mut l { p.y = 99 }
    show("lane changed", (&l, &lanes[2]));
    let mut swapped = Lane::False;
    std::mem::swap(&mut swapped, &mut l);
    show("swapped", (&swapped, &l));
    show("Option<Lane>", Some(Lane::False).map(|l| l == Lane::False));

    // Disposal
    let mut d = Disposal::None;
    show("none", run(&d));
    add(&mut d, Rc::new(|| 1));
    show("one", run(&d));
    let k = Cell::new(10);
    let k = Rc::new(k);
    let k2 = k.clone();
    add(&mut d, Rc::new(move || { k2.set(k2.get() + 1); k2.get() }));
    show("many", run(&d));
    add(&mut d, Rc::new(|| 100));
    show("many more", (run(&d), k.get()));
    let kind = |d: &Disposal| match d { Disposal::None => "none", Disposal::One(_) => "one", Disposal::Many(_) => "many" };
    show("kinds", [kind(&Disposal::None), kind(&Disposal::One(Rc::new(|| 0))), kind(&d)]);
    let taken = std::mem::replace(&mut d, Disposal::None);
    show("taken", (kind(&taken), kind(&d), run(&taken)));

    // WriteArg
    let p = Point { x: 1, y: 1 };
    show("value", apply(p, WriteArg::Value(Point { x: 5, y: 6 })));
    show("update", apply(p, WriteArg::Update(Box::new(|q| Point { x: q.x + 1, y: q.y * 3 }))));
    let ws: Vec<WriteArg> = (0..4).map(|i| if i % 2 == 0 { WriteArg::Value(Point { x: i, y: i }) } else { WriteArg::Update(Box::new(move |q| Point { x: q.x * i, y: 0 })) }).collect();
    show("writes", ws.into_iter().fold(Point { x: 2, y: 2 }, apply));

    // Shape: Copy
    let mut a = SHAPES;
    let b = a;
    for s in a.iter_mut() { bump(s) }
    show("bumped", a);
    show("copy kept", b);
    show("consts", SHAPES);
    let mut c = Shape::P(Point { x: 0, y: 0 });
    let c0 = c;
    bump(&mut c);
    show("copy of one", (c, c0, c == c0));
    let cell = Cell::new(Shape::Big(3));
    cell.set(Shape::P(Point { x: -1, y: -2 }));
    let got = cell.get();
    cell.set(Shape::Nothing);
    show("cell", (got, cell.get()));
    let arr = [Shape::F(f64::NAN); 3];
    show("nan", arr.iter().all(|s| matches!(s, Shape::F(f) if f.is_nan())));
    let mut grid = [[Shape::P(Point { x: 7, y: 7 }); 2]; 2];
    let row = grid[0];
    bump(&mut grid[0][1]);
    show("grid", (grid, row));

    // Outer / Inner
    let os: Vec<Outer> = (0..8).map(pick).collect();
    show("outers", &os);
    show("static outer", &OUTER);
    let mut o = os[1].clone();
    if let Outer::A(Inner::Y(s)) = &mut o { s.push('!') }
    show("outer changed", (&o, &os[1]));
    show("outer eq", (os[0] == Outer::A(Inner::X(0)), os[3] == Outer::C, os[2] == os[6]));

    // Tree
    let t = build(5);
    show("tree", (sum(&t), depth(&t)));
    show("leaf", Tree::Leaf(3));

    // Key in a HashMap
    let mut h: HashMap<Key, u32> = HashMap::new();
    h.insert(Key::Id(1), 10);
    h.insert(Key::Name("a".into()), 20);
    h.insert(Key::Anon, 30);
    *h.get_mut(&Key::Id(1)).unwrap() += 1;
    let mut kv: Vec<(Key, u32)> = h.into_iter().collect();
    kv.sort_by_key(|x| x.1);
    show("map", kv);

    // generic
    let e1: Vec<Either<u32, String>> = vec![Either::Left(1), Either::Right("r".into())];
    let e2: Vec<Either<u32, u32>> = vec![Either::Left(1), Either::Right(1)];
    show("either", (&e1, &e2, e2[0] == e2[1]));
    let e3: Either<bool, Either<u32, String>> = Either::Right(Either::Left(4));
    show("nested either", &e3);

    // through raw pointers and MaybeUninit
    let mut slot = MaybeUninit::<Mixed>::uninit();
    slot.write(Mixed::Num(77));
    let mm = unsafe { slot.assume_init() };
    show("maybeuninit", describe(&mm));
    let mut target = Lane::True;
    let ptr: *mut Lane = &mut target;
    unsafe { ptr.write(Lane::Node(Box::new(Point { x: 8, y: 8 }))) }
    let back = unsafe { ptr.read() };
    std::mem::forget(target);
    show("raw", back);

    // classes still
    let tn = [TwoNums::A(1), TwoNums::B(1)];
    show("two nums", (tn, tn[0] == tn[1]));
    let byte = 5u8;
    let wr = [WithRaw::P(&byte), WithRaw::N(true)];
    show("with raw", wr.iter().map(|w| match w { WithRaw::P(p) => (unsafe { **p }) as i32, WithRaw::N(b) => *b as i32 }).collect::<Vec<_>>());
}
