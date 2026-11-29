//! Microtasks and timers: JS's own on the web; natively, a small event loop with JS's order.
//!
//! The contract (both targets): a microtask runs after the code that queued it and before anything else; microtasks
//! run in the order queued, and all of them run before the next timer callback. Timer callbacks run in the order of
//! their due times, then of being set. A delay below 1 ms is 1 ms (as in Node).

/// A timer from [`set_timeout`], for [`clear_timeout`].
#[derive(Clone)]
pub struct Timeout(imp::Id);
impl Timeout {
    /// Node's `timeout.unref()`: the timer no longer keeps the loop alive. Natively [`run`] returns when only such
    /// timers are left (one due before then still runs); on the web, the host's own (Node's; a browser has none, and
    /// its page never "finishes").
    pub fn unref(&self) -> &Self { imp::unref_timeout(&self.0); self }
}
/// A repeating timer from [`set_interval`], for [`clear_interval`].
#[derive(Clone)]
pub struct Interval(imp::IntervalId);
impl Interval {
    /// Node's `interval.unref()`: the interval no longer keeps the loop alive, so [`run`] (and `test_async`) can
    /// return while it is set; it still runs whenever it is due before then. On the web, the host's own.
    pub fn unref(&self) -> &Self { imp::unref_interval(&self.0); self }
}

/// `queueMicrotask(f)`
pub fn queue_microtask(f: impl FnOnce() + 'static) { imp::queue_microtask(Box::new(f)) }
/// `setTimeout(f, ms)`
pub fn set_timeout(f: impl FnOnce() + 'static, ms: f64) -> Timeout { Timeout(imp::set_timeout(Box::new(f), ms)) }
/// `clearTimeout(t)`: does nothing for a timer that already ran
pub fn clear_timeout(t: &Timeout) { imp::clear_timeout(&t.0) }
/// `setInterval(f, ms)`: `f` every `ms` (below 1 ms, 1 ms), the first time after `ms`, until [`clear_interval`]
pub fn set_interval(f: impl Fn() + 'static, ms: f64) -> Interval { Interval(imp::set_interval(std::rc::Rc::new(f), ms)) }
/// `clearInterval(i)`: from inside its own callback too
pub fn clear_interval(i: &Interval) { imp::clear_interval(&i.0) }
/// Runs the event loop until nothing is left: every microtask, then each timer when it is due, until only timers that
/// don't keep it alive ([`Timeout::unref`], [`Interval::unref`]) remain. On the web the host runs its own loop, and
/// this does nothing.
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

    use std::collections::HashMap;
    use std::rc::Rc;

    pub type Id = (Instant, u64);
    pub type IntervalId = u64;
    type Job = Box<dyn FnOnce()>;
    /// a timer's job, and whether it keeps `run` going (not unref'd)
    struct Timer { job: Job, keep: bool }
    /// a repeating timer: its callback, period, the timer for its next run, and whether it keeps `run` going
    struct Repeat { f: Rc<dyn Fn()>, ms: f64, next: Id, keep: bool }
    struct Loop { micro: VecDeque<Job>, timers: BTreeMap<Id, Timer>, repeats: HashMap<IntervalId, Repeat>, seq: u64 }
    crate::thread_local! {
        static LOOP: RefCell<Loop> = RefCell::new(Loop { micro: VecDeque::new(), timers: BTreeMap::new(), repeats: HashMap::new(), seq: 0 });
        static WAKER: RefCell<Option<std::rc::Rc<dyn Fn()>>> = const { RefCell::new(None) };
    }
    pub fn set_waker(f: Box<dyn Fn()>) { WAKER.with(|w| *w.borrow_mut() = Some(f.into())) }
    /// (outside any borrow of the loop: the waker may queue work itself)
    fn wake() { if let Some(w) = WAKER.try_with(|w| w.borrow().clone()).ok().flatten() { w() } }

    /// (while the thread ends, its loop is gone and the job can never run: it is dropped)
    pub fn queue_microtask(f: Job) { if LOOP.try_with(|l| l.borrow_mut().micro.push_back(f)).is_ok() { wake() } }
    /// a delay as JS takes it: below 1 ms (or NaN), 1 ms; at most 2^31 - 1 ms
    fn delay(ms: f64) -> f64 { if ms.is_nan() || ms < 1.0 { 1.0 } else { ms.min(2_147_483_647.0) } }
    fn insert(at: Instant, f: Job, keep: bool) -> Id {
        LOOP.with(|l| {
            let mut l = l.borrow_mut();
            l.seq += 1;
            let id = (at, l.seq);
            l.timers.insert(id, Timer { job: f, keep });
            id
        })
    }
    pub fn set_timeout(f: Job, ms: f64) -> Id {
        let id = insert(Instant::now() + Duration::from_secs_f64(delay(ms) / 1000.0), f, true);
        wake();
        id
    }
    pub fn clear_timeout(id: &Id) { LOOP.with(|l| { l.borrow_mut().timers.remove(id); }) }
    pub fn unref_timeout(id: &Id) { LOOP.with(|l| if let Some(t) = l.borrow_mut().timers.get_mut(id) { t.keep = false }) }

    pub fn set_interval(f: Rc<dyn Fn()>, ms: f64) -> IntervalId {
        let ms = delay(ms);
        let n = LOOP.with(|l| { let mut l = l.borrow_mut(); l.seq += 1; let n = l.seq; l.repeats.insert(n, Repeat { f, ms, next: (Instant::now(), 0), keep: true }); n });
        arm(n, Instant::now() + Duration::from_secs_f64(ms / 1000.0));
        wake();
        n
    }
    /// sets the timer for an interval's next run
    fn arm(n: IntervalId, at: Instant) {
        let Some(keep) = LOOP.with(|l| l.borrow().repeats.get(&n).map(|r| r.keep)) else { return };
        let id = insert(at, Box::new(move || fire(n)), keep);
        LOOP.with(|l| if let Some(r) = l.borrow_mut().repeats.get_mut(&n) { r.next = id });
    }
    /// an interval's run: its callback, then (unless it cleared itself) its next run, one period after this one was
    /// due (or now, if that has passed: a slow callback doesn't make it run several times in a row)
    fn fire(n: IntervalId) {
        let Some((f, ms, due)) = LOOP.with(|l| l.borrow().repeats.get(&n).map(|r| (r.f.clone(), r.ms, r.next.0))) else { return };
        f();
        let next = (due + Duration::from_secs_f64(ms / 1000.0)).max(Instant::now());
        arm(n, next);
    }
    pub fn clear_interval(n: &IntervalId) {
        LOOP.with(|l| { let mut l = l.borrow_mut(); if let Some(r) = l.repeats.remove(n) { l.timers.remove(&r.next); } })
    }
    pub fn unref_interval(n: &IntervalId) {
        LOOP.with(|l| {
            let mut l = l.borrow_mut();
            let Some(r) = l.repeats.get_mut(n) else { return };
            r.keep = false;
            let id = r.next;
            if let Some(t) = l.timers.get_mut(&id) { t.keep = false }
        })
    }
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
            match due { Some((_, t)) => (t.job)(), None => break }
        }
        LOOP.with(|l| l.borrow().timers.first_key_value().map(|(id, _)| id.0.saturating_duration_since(Instant::now())))
    }
    pub fn run() {
        loop {
            run_microtasks();
            // (only timers that don't keep the loop alive left: done, as Node's loop is)
            let Some((id, t)) = LOOP.with(|l| { let mut l = l.borrow_mut(); if l.timers.values().any(|t| t.keep) { l.timers.pop_first() } else { None } }) else { return };
            let now = Instant::now();
            if id.0 > now { std::thread::sleep(id.0 - now) }
            (t.job)();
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
        #[link_name = "js:= setInterval(() => { try { $0(); } catch (e) { if (!$testThrow(e)) throw e; } }, $1)"]
        fn interval(f: Js, ms: f64) -> Js;
        #[link_name = "js:= clearInterval($0)"]
        fn clear_iv(t: Js);
        // (Node's timers have unref; a browser's are numbers, and its page never finishes)
        #[link_name = "js:= typeof $0?.unref === \"function\" && $0.unref()"]
        fn unref(t: Js);
    }
    pub fn queue_microtask(f: Box<dyn FnOnce()>) { unsafe { queue(once0(f)) } }
    pub fn set_timeout(f: Box<dyn FnOnce()>, ms: f64) -> Id { unsafe { timeout(once0(f), ms) } }
    pub fn clear_timeout(id: &Id) { unsafe { clear(*id) } }
    pub type IntervalId = Js;
    pub fn set_interval(f: std::rc::Rc<dyn Fn()>, ms: f64) -> IntervalId { unsafe { interval(crate::js::closure0(move || f()), ms) } }
    pub fn clear_interval(id: &IntervalId) { unsafe { clear_iv(*id) } }
    pub fn unref_timeout(id: &Id) { unsafe { unref(*id) } }
    pub fn unref_interval(id: &IntervalId) { unsafe { unref(*id) } }
    pub fn run() {}
    pub fn run_ready() -> Option<core::time::Duration> { None }
    pub fn set_waker(_f: Box<dyn Fn()>) {}
}
