//! Three reactive workloads on lazuli-signals (the same in solid.mjs, leptosbench, floem.rs and sycamore.rs):
//!   A wide: 1,000 signals, a memo on each (x2), a memo summing them, an effect on the sum; a round writes one signal
//!   B deep: a chain of 1,000 memos (+1 each) from one signal, an effect on the last; a round writes the signal
//!   C effects: 1,000 signals with an effect each; a round writes all of them, then one flush
use lazuli_signals::core::core::{computed, read, setSignal, signal};
use lazuli_signals::core::effect::effect;
use lazuli_signals::core::owner::createRoot;
use lazuli_signals::core::scheduler::flush;
use lazuli_signals::core::types::{WriteArg, N};
use port::{Func, Value};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

fn num(n: i32) -> Value { Value::with_eq(n) }
fn get(n: &N) -> i32 { read(n).unwrap().get::<i32>() }
fn set(n: &N, v: i32) { setSignal(n, WriteArg::Value(num(v))).unwrap(); }
fn memo(f: impl Fn() -> i32 + 'static) -> N { computed(Func::from_rc(Rc::new(move |_| Ok(num(f())))), None).unwrap() }
fn on(node: &N, f: impl Fn(i32) + 'static) {
    let n = node.clone();
    createRoot(move |_| effect(
        Func::from_rc(Rc::new(move |_| read(&n))),
        Func::from_rc(Rc::new(move |v: Value, _: Value| { f(v.get::<i32>()); Ok(None) })),
        None, None), None, false).unwrap();
}
fn time(label: &str, rounds: usize, made: std::time::Duration, run: impl FnOnce(), check: impl FnOnce() -> i64) {
    let t = Instant::now();
    run();
    let ran = t.elapsed();
    println!("{label} check {} | create {:.2} ms | {:.1} µs per round", check(), made.as_secs_f64() * 1e3, ran.as_secs_f64() * 1e6 / rounds as f64);
}

fn wide() {
    let n = 1000;
    let t0 = Instant::now();
    let sigs: Vec<N> = (0..n).map(|i| signal(num(i as i32), None)).collect();
    let memos: Rc<Vec<N>> = Rc::new(sigs.iter().map(|s| { let s = s.clone(); memo(move || get(&s) * 2) }).collect());
    let ms = memos.clone();
    let sum = memo(move || ms.iter().map(get).sum());
    let seen = Rc::new(Cell::new(0));
    let sn = seen.clone();
    on(&sum, move |v| sn.set(v));
    flush().unwrap();
    let rounds = 20000;
    time("A wide   ", rounds, t0.elapsed(), || for r in 0..rounds { set(&sigs[(r * 7) % n], r as i32); flush().unwrap(); }, || seen.get() as i64);
}

fn deep() {
    let t0 = Instant::now();
    let s = signal(num(0), None);
    let mut last = s.clone();
    for _ in 0..1000 { let p = last.clone(); last = memo(move || get(&p) + 1); }
    let seen = Rc::new(Cell::new(0));
    let sn = seen.clone();
    on(&last, move |v| sn.set(v));
    flush().unwrap();
    let rounds = 2000 * std::env::var("SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    time("B deep   ", rounds, t0.elapsed(), || for r in 0..rounds { set(&s, r as i32); flush().unwrap(); }, || seen.get() as i64);
}

fn effects() {
    let n = 1000;
    let t0 = Instant::now();
    let sigs: Vec<N> = (0..n).map(|i| signal(num(i as i32), None)).collect();
    let total = Rc::new(Cell::new(0i64));
    for s in &sigs { let t = total.clone(); on(s, move |v| t.set(t.get() + v as i64)); }
    flush().unwrap();
    let rounds = 200;
    time("C effects", rounds, t0.elapsed(), || for r in 0..rounds { for (i, s) in sigs.iter().enumerate() { set(s, (r * n + i) as i32); } flush().unwrap(); }, || total.get());
}

fn main() {
    wide();
    deep();
    effects();
}
