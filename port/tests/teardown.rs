//! Values dropped as a thread ends, natively: a thread-local touched before the thread's first object is destroyed
//! after gcmodule's object space, and dropping the values it holds must not touch the freed space (it was a
//! use-after-free, seen under AddressSanitizer). Garbage cycles are still freed when the thread ends; what is
//! still held then is leaked with the thread. Native only: it needs threads.
#![cfg(not(limonite))]
use port::{Func, Obj, Object, PropertyKey, Slot, Thrown, Trace, Value};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// counts drops, across threads
struct Probe(Arc<AtomicU32>);
impl Drop for Probe { fn drop(&mut self) { self.0.fetch_add(1, Ordering::SeqCst); } }
impl Trace for Probe { fn is_type_tracked() -> bool { false } }

type F = Func<dyn Fn() -> u32>;
struct Node { f: Slot<Option<F>>, n: u32, _probe: Probe }
impl port::WeakKeyed for Node {}
impl Trace for Node {
    fn trace(&self, t: &mut gcmodule::Tracer) { self.f.trace(t) }
    fn is_type_tracked() -> bool { true }
}
/// a node in a cycle through a traced closure: a → f → a
fn cycle(drops: &Arc<AtomicU32>) -> Obj<Node> {
    let a = Obj::new(Node { f: Slot::new(None), n: 1, _probe: Probe(drops.clone()) });
    a.f.set(Some(Func::traced(a.clone(), |o: &Obj<Node>| o.n)));
    a
}

#[derive(Default)]
struct Held { values: Vec<Value>, nodes: Vec<Obj<Node>>, thrown: Option<Thrown>, f: Option<F> }
thread_local! { static HOLD: RefCell<Held> = RefCell::new(Held::default()); }

fn in_a_thread(f: impl FnOnce() + Send + 'static) { std::thread::spawn(f).join().unwrap() }

#[test]
fn values_in_a_thread_local_registered_before_the_space() {
    let drops = Arc::new(AtomicU32::new(0));
    let d = drops.clone();
    in_a_thread(move || {
        // registered first, so destroyed after the space
        HOLD.with(|h| { let _ = h.borrow(); });
        let o = Object::new();
        o.set(&PropertyKey::str("self"), o.to_value()).unwrap();
        let held = cycle(&d);
        let f: F = Func::traced(held.clone(), |o: &Obj<Node>| o.n + 1);
        HOLD.with(|h| {
            let mut h = h.borrow_mut();
            h.values.push(o.to_value());
            h.values.push(Value::keyed(held.clone()));
            h.nodes.push(held);
            h.thrown = Some(Thrown::traced(o));
            h.f = Some(f);
        });
    });
    // still held when the thread ended: leaked with it, never freed (nor dropped after the space was)
    assert_eq!(drops.load(Ordering::SeqCst), 0);
}

#[test]
fn garbage_cycles_are_freed_when_a_thread_ends() {
    let drops = Arc::new(AtomicU32::new(0));
    let d = drops.clone();
    in_a_thread(move || {
        HOLD.with(|h| { let _ = h.borrow(); });
        drop(cycle(&d));
        assert_eq!(d.load(Ordering::SeqCst), 0);
    });
    assert_eq!(drops.load(Ordering::SeqCst), 1);
}

#[test]
fn many_threads() {
    let hs: Vec<_> = (0..8).map(|i| std::thread::spawn(move || {
        if i % 2 == 0 { HOLD.with(|h| { let _ = h.borrow(); }) }
        let o = Object::new();
        HOLD.with(|h| h.borrow_mut().values.push(o.to_value()));
    })).collect();
    for h in hs { h.join().unwrap() }
}
