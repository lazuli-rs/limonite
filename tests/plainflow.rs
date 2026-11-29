// Control flow that the backend writes as plain if/else, && and ||, without labelled blocks (js.rs shortcircuit, sink,
// hoist_default, not; tree.rs drop_tail, branch): each shape with inputs that take every way through it, and tests
// with side effects, so their order and how many of them run show.
use std::cell::Cell;

thread_local! { static LOG: Cell<u32> = const { Cell::new(0) }; }
#[inline(never)]
fn seen(k: u32, v: bool) -> bool { LOG.with(|l| l.set(l.get() * 7 + k)); v }
fn log() -> u32 { LOG.with(|l| l.replace(0)) }

// if (a) { if (b) X else C } else C, and its other three forms
#[inline(never)]
fn and_then(a: bool, b: bool) -> u32 { if seen(1, a) { if seen(2, b) { return 10 } } seen(3, true); 20 }
#[inline(never)]
fn and_not(a: bool, b: bool) -> u32 { if seen(1, a) { if !seen(2, b) { return 11 } } seen(3, true); 21 }
#[inline(never)]
fn or_else(a: bool, b: bool) -> u32 { if !seen(1, a) { if seen(2, b) { seen(4, true); return 12 } seen(5, true); return 13 } seen(3, true); 22 }
// a chain of them, as `?` and pattern guards give
#[inline(never)]
fn chain(x: Option<u32>, y: Option<u32>, z: bool) -> u32 {
    match (x, y) {
        (Some(a), Some(b)) if a > b && seen(1, z) => a - b,
        (Some(a), _) if a % 2 == 0 => a,
        _ => 99,
    }
}
// x = v on one way out, x = default on the others, at different depths
#[inline(never)]
fn default_at_depth(o: Option<Option<u32>>, gate: bool) -> Option<u32> {
    let mut v = None;
    if gate {
        if let Some(Some(x)) = o { if x > 3 { v = Some(x * 2) } }
    }
    v
}
#[inline(never)]
fn take_or(c: &Cell<Option<u32>>, init: Option<&Cell<Option<u32>>>) -> u32 {
    let value = match init.and_then(|i| i.take()) { Some(v) => v, None => 7 };
    c.set(Some(value));
    value + 1
}
// both ways end with the same statement
#[inline(never)]
fn same_tail(a: bool, n: &mut Vec<u32>) -> usize {
    if seen(1, a) { n.push(1); n.push(9) } else { n.push(9) }
    n.len()
}
// a break out of a block, deep in an if
#[inline(never)]
fn early(v: &[i32]) -> i32 {
    let mut out = 0;
    if !v.is_empty() {
        if v[0] < 0 { out = -1 } else {
            for (i, x) in v.iter().enumerate() {
                if *x == 0 { out = i as i32; break }
                if *x > 100 { return 1000 }
                out += x;
            }
        }
    }
    out * 2
}
// a loop last in a block that its own break leaves
#[inline(never)]
fn last_loop(mut n: u32, gate: bool) -> u32 {
    let mut steps = 0;
    if gate {
        loop {
            if n == 1 { break }
            n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
            steps += 1;
            if steps > 50 { break }
        }
    }
    steps
}
// negated tests on floats: !(x < y) is not x >= y for NaN
#[inline(never)]
fn floats(x: f64, y: f64, b: bool) -> u32 {
    let mut r = 0;
    if !(x < y || !b) { r += 1 }
    if !(x >= y && b) { r += 2 }
    if !(x.is_nan() || y > 0.0) { r += 4 }
    r
}

fn main() {
    for a in [false, true] { for b in [false, true] {
        println!("{a} {b}: {} {} | {} {} | {} {}", and_then(a, b), log(), and_not(a, b), log(), or_else(a, b), log());
        let mut n = vec![];
        println!("  tail {} {:?} {}", same_tail(a, &mut n), n, log());
    } }
    for (x, y) in [(None, None), (Some(5), Some(3)), (Some(4), Some(9)), (Some(3), Some(1)), (Some(7), None)] {
        for z in [false, true] { print!("{} ", chain(x, y, z)); log(); }
    }
    println!();
    for o in [None, Some(None), Some(Some(2)), Some(Some(5))] { for g in [false, true] { print!("{:?} ", default_at_depth(o, g)) } }
    println!();
    let c = Cell::new(None);
    let i = Cell::new(Some(40));
    println!("{} {:?} {:?}", take_or(&c, None), c.get(), i.get());
    println!("{} {:?} {:?}", take_or(&c, Some(&i)), c.get(), i.get());
    println!("{} {:?} {:?}", take_or(&c, Some(&i)), c.get(), i.get());
    for v in [&[][..], &[-3, 4], &[1, 2, 0, 5], &[1, 2, 3], &[5, 200, 0]] { print!("{} ", early(v)) }
    println!();
    for (n, g) in [(1, true), (6, true), (27, true), (7, false)] { print!("{} ", last_loop(n, g)) }
    println!();
    for (x, y) in [(1.0, 2.0), (2.0, 1.0), (f64::NAN, 1.0), (1.0, f64::NAN), (-1.0, -2.0)] {
        for b in [false, true] { print!("{} ", floats(x, y, b)) }
    }
    println!();
}
