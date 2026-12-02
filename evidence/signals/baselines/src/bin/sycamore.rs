//! The workloads of sigbench (A wide, B deep, C effects) on sycamore-reactive: effects run when a signal is set (C's
//! writes are batched, as the others flush once).
use sycamore_reactive::{batch, create_effect, create_memo, create_root, create_signal, ReadSignal, Signal};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

fn time(label: &str, rounds: usize, made: std::time::Duration, run: impl FnOnce(), check: impl FnOnce() -> i64) {
    let t = Instant::now();
    run();
    let ran = t.elapsed();
    println!("{label} check {} | create {:.2} ms | {:.1} µs per round", check(), made.as_secs_f64() * 1e3, ran.as_secs_f64() * 1e6 / rounds as f64);
}

fn main() {
    let _root = create_root(|| {
        {
            let n = 1000;
            let t0 = Instant::now();
            let sigs: Vec<Signal<i32>> = (0..n).map(|i| create_signal(i as i32)).collect();
            let memos: Rc<Vec<ReadSignal<i32>>> = Rc::new(sigs.iter().map(|s| { let s = *s; create_memo(move || s.get() * 2) }).collect());
            let ms = memos.clone();
            let sum = create_memo(move || ms.iter().map(|m| m.get()).sum::<i32>());
            let seen = Rc::new(Cell::new(0));
            let sn = seen.clone();
            create_effect(move || sn.set(sum.get()));
            let rounds = 20000;
            time("A wide   ", rounds, t0.elapsed(), || for r in 0..rounds { sigs[(r * 7) % n].set(r as i32); }, || seen.get() as i64);
        }
        {
            let t0 = Instant::now();
            let s = create_signal(0);
            let mut last = create_memo(move || s.get() + 1);
            for _ in 1..1000 { let p = last; last = create_memo(move || p.get() + 1); }
            let seen = Rc::new(Cell::new(0));
            let sn = seen.clone();
            create_effect(move || sn.set(last.get()));
            let rounds = 2000;
            time("B deep   ", rounds, t0.elapsed(), || for r in 0..rounds { s.set(r as i32); }, || seen.get() as i64);
        }
        {
            let n = 1000;
            let t0 = Instant::now();
            let sigs: Vec<Signal<i32>> = (0..n).map(|i| create_signal(i as i32)).collect();
            let total = Rc::new(Cell::new(0i64));
            for s in &sigs { let (s, t) = (*s, total.clone()); create_effect(move || t.set(t.get() + s.get() as i64)); }
            let rounds = 200;
            time("C effects", rounds, t0.elapsed(), || for r in 0..rounds { batch(|| for (i, s) in sigs.iter().enumerate() { s.set((r * n + i) as i32); }); }, || total.get());
        }
    });
}
