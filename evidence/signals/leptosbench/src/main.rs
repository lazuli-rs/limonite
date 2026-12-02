//! The workloads of sigbench (A wide, B deep, C effects) on Leptos's reactive_graph; render effects run by the local
//! executor (`poll_local` stands for the flush).
use any_spawner::Executor;
use reactive_graph::computed::ArcMemo;
use reactive_graph::effect::RenderEffect;
use reactive_graph::owner::Owner;
use reactive_graph::signal::ArcRwSignal;
use reactive_graph::traits::{Get, Set};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

fn time(label: &str, rounds: usize, made: std::time::Duration, run: impl FnOnce(), check: impl FnOnce() -> i64) {
    let t = Instant::now();
    run();
    let ran = t.elapsed();
    println!("{label} check {} | create {:.2} ms | {:.1} µs per round", check(), made.as_secs_f64() * 1e3, ran.as_secs_f64() * 1e6 / rounds as f64);
}

fn main() {
    Executor::init_futures_executor().expect("an executor");
    let owner = Owner::new();
    owner.set();
    let mut keep: Vec<RenderEffect<()>> = vec![];
    {
        let n = 1000;
        let t0 = Instant::now();
        let sigs: Vec<ArcRwSignal<i32>> = (0..n).map(|i| ArcRwSignal::new(i as i32)).collect();
        let memos: Arc<Vec<ArcMemo<i32>>> = Arc::new(sigs.iter().map(|s| { let s = s.clone(); ArcMemo::new(move |_| s.get() * 2) }).collect());
        let ms = memos.clone();
        let sum = ArcMemo::new(move |_| ms.iter().map(|m| m.get()).sum::<i32>());
        let seen = Rc::new(Cell::new(0));
        let sn = seen.clone();
        keep.push(RenderEffect::new(move |_| sn.set(sum.get())));
        Executor::poll_local();
        let rounds = 20000;
        time("A wide   ", rounds, t0.elapsed(), || for r in 0..rounds { sigs[(r * 7) % n].set(r as i32); Executor::poll_local(); }, || seen.get() as i64);
    }
    {
        let t0 = Instant::now();
        let s = ArcRwSignal::new(0);
        let s2 = s.clone();
        let mut last = ArcMemo::new(move |_| s2.get());
        for _ in 0..1000 { let p = last.clone(); last = ArcMemo::new(move |_| p.get() + 1); }
        let seen = Rc::new(Cell::new(0));
        let sn = seen.clone();
        keep.push(RenderEffect::new(move |_| sn.set(last.get())));
        Executor::poll_local();
        let rounds = 2000;
        // (one more memo than the others' chain: the signal's own read; the checksum is one less)
        time("B deep   ", rounds, t0.elapsed(), || for r in 0..rounds { s.set(r as i32); Executor::poll_local(); }, || seen.get() as i64);
    }
    {
        let n = 1000;
        let t0 = Instant::now();
        let sigs: Vec<ArcRwSignal<i32>> = (0..n).map(|i| ArcRwSignal::new(i as i32)).collect();
        let total = Rc::new(Cell::new(0i64));
        for s in &sigs { let (s, t) = (s.clone(), total.clone()); keep.push(RenderEffect::new(move |_| t.set(t.get() + s.get() as i64))); }
        Executor::poll_local();
        let rounds = 200;
        time("C effects", rounds, t0.elapsed(), || for r in 0..rounds { for (i, s) in sigs.iter().enumerate() { s.set((r * n + i) as i32); } Executor::poll_local(); }, || total.get());
    }
}
