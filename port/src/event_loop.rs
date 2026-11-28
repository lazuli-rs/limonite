//! Microtasks and timers: JS's own on the web; natively, a small event loop with JS's order.
//!
//! The contract (both targets): a microtask runs after the code that queued it and before anything else; microtasks
//! run in the order queued, and all of them run before the next timer callback. Timer callbacks run in the order of
//! their due times, then of being set. A delay below 1 ms is 1 ms (as in Node).

/// A timer from [`set_timeout`], for [`clear_timeout`].
#[derive(Clone)]
pub struct Timeout(imp::Id);

/// `queueMicrotask(f)`
pub fn queue_microtask(f: impl FnOnce() + 'static) { imp::queue_microtask(Box::new(f)) }
/// `setTimeout(f, ms)`
pub fn set_timeout(f: impl FnOnce() + 'static, ms: f64) -> Timeout { Timeout(imp::set_timeout(Box::new(f), ms)) }
/// `clearTimeout(t)`: does nothing for a timer that already ran
pub fn clear_timeout(t: &Timeout) { imp::clear_timeout(&t.0) }
/// Runs the event loop until nothing is left: every microtask, then each timer when it is due. On the web the host
/// runs its own loop, and this does nothing.
pub fn run() { imp::run() }
/// One step for a host that owns the thread's loop (a native window): every queued microtask, then each timer already
/// due (in order, each followed by the microtasks it queued), without waiting. Returns how long until the next timer
/// is due (`None`: none is set), for the host to wake then. On the web the host runs the loop: nothing, `None`.
pub fn run_ready() -> Option<core::time::Duration> { imp::run_ready() }
/// Called whenever work is queued (a microtask, or a timer set), so a host that sleeps between frames can wake and
/// call [`run_ready`]. Replaces the previous one. On the web: never called.
pub fn set_waker(f: impl Fn() + 'static) { imp::set_waker(Box::new(f)) }

#[cfg(not(limonite))]
mod imp {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, VecDeque};
    use std::time::{Duration, Instant};

    pub type Id = (Instant, u64);
    type Job = Box<dyn FnOnce()>;
    struct Loop { micro: VecDeque<Job>, timers: BTreeMap<Id, Job>, seq: u64 }
    thread_local! {
        static LOOP: RefCell<Loop> = RefCell::new(Loop { micro: VecDeque::new(), timers: BTreeMap::new(), seq: 0 });
        static WAKER: RefCell<Option<std::rc::Rc<dyn Fn()>>> = const { RefCell::new(None) };
    }
    pub fn set_waker(f: Box<dyn Fn()>) { WAKER.with(|w| *w.borrow_mut() = Some(f.into())) }
    /// (outside any borrow of the loop: the waker may queue work itself)
    fn wake() { if let Some(w) = WAKER.try_with(|w| w.borrow().clone()).ok().flatten() { w() } }

    /// (while the thread ends, its loop is gone and the job can never run: it is dropped)
    pub fn queue_microtask(f: Job) { if LOOP.try_with(|l| l.borrow_mut().micro.push_back(f)).is_ok() { wake() } }
    pub fn set_timeout(f: Job, ms: f64) -> Id {
        let ms = if ms.is_nan() || ms < 1.0 { 1.0 } else { ms.min(2_147_483_647.0) };
        let id = LOOP.with(|l| {
            let mut l = l.borrow_mut();
            l.seq += 1;
            let id = (Instant::now() + Duration::from_secs_f64(ms / 1000.0), l.seq);
            l.timers.insert(id, f);
            id
        });
        wake();
        id
    }
    pub fn clear_timeout(id: &Id) { LOOP.with(|l| { l.borrow_mut().timers.remove(id); }) }
    fn run_microtasks() {
        // each job runs with the queue released, so it can queue more
        while let Some(f) = LOOP.with(|l| l.borrow_mut().micro.pop_front()) { f() }
    }
    pub fn run_ready() -> Option<Duration> {
        // timers due by the start of the step; one a callback sets for "now" waits for the next step, as a JS timer
        // set during a task never runs in that task
        let now = Instant::now();
        loop {
            run_microtasks();
            let due = LOOP.with(|l| {
                let mut l = l.borrow_mut();
                match l.timers.first_key_value() { Some((id, _)) if id.0 <= now => l.timers.pop_first(), _ => None }
            });
            match due { Some((_, f)) => f(), None => break }
        }
        LOOP.with(|l| l.borrow().timers.first_key_value().map(|(id, _)| id.0.saturating_duration_since(Instant::now())))
    }
    pub fn run() {
        loop {
            run_microtasks();
            let Some((id, f)) = LOOP.with(|l| l.borrow_mut().timers.pop_first()) else { return };
            let now = Instant::now();
            if id.0 > now { std::thread::sleep(id.0 - now) }
            f();
        }
    }
}

#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use crate::js::{once0, Js};
    pub type Id = Js;
    unsafe extern "C" {
        // a panic in a test that finishes later fails that test instead of escaping (runtime/rt.js, $testThrow)
        #[link_name = "js:= queueMicrotask(() => { try { $0(); } catch (e) { if (!$testThrow(e)) throw e; } })"]
        fn queue(f: Js);
        #[link_name = "js:= setTimeout(() => { try { $0(); } catch (e) { if (!$testThrow(e)) throw e; } }, $1)"]
        fn timeout(f: Js, ms: f64) -> Js;
        #[link_name = "js:= clearTimeout($0)"]
        fn clear(t: Js);
    }
    pub fn queue_microtask(f: Box<dyn FnOnce()>) { unsafe { queue(once0(f)) } }
    pub fn set_timeout(f: Box<dyn FnOnce()>, ms: f64) -> Id { unsafe { timeout(once0(f), ms) } }
    pub fn clear_timeout(id: &Id) { unsafe { clear(*id) } }
    pub fn run() {}
    pub fn run_ready() -> Option<core::time::Duration> { None }
    pub fn set_waker(_f: Box<dyn Fn()>) {}
}
