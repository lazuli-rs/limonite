//! Rust `async` on top of [`Promise`]: `promise.await`, a single-threaded executor that polls on microtasks
//! ([`spawn_local`]), and [`test_async`] for tests that run on both targets.
//!
//! An `.await` of a settled promise takes two microtasks here (the promise's reaction, then the task's poll), where a
//! JS `await` takes one; that is the same on both targets, so code using this means the same on both. JS-facing
//! timing (what Solid's tests count) goes through `Promise` handlers, which are JS's exactly.
use crate::{event_loop::queue_microtask, promise::{Next, Promise}, thrown::Thrown};
use core::future::{Future, IntoFuture};
use core::pin::Pin;
use core::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// `promise.await`: the value, or `Err` with what it was rejected with
pub struct PromiseFuture<T: 'static> { p: Option<Promise<T>>, slot: Rc<RefCell<(Option<Result<T, Thrown>>, Option<Waker>)>> }
impl<T: Clone + 'static> IntoFuture for Promise<T> {
    type Output = Result<T, Thrown>;
    type IntoFuture = PromiseFuture<T>;
    fn into_future(self) -> PromiseFuture<T> { PromiseFuture { p: Some(self), slot: Rc::new(RefCell::new((None, None))) } }
}
impl<T: Clone + 'static> Future for PromiseFuture<T> {
    type Output = Result<T, Thrown>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<T, Thrown>> {
        if let Some(p) = self.p.take() {
            let (a, b) = (self.slot.clone(), self.slot.clone());
            let land = |s: Rc<RefCell<(Option<Result<T, Thrown>>, Option<Waker>)>>, o: Result<T, Thrown>| {
                let w = { let mut s = s.borrow_mut(); s.0 = Some(o); s.1.take() };
                if let Some(w) = w { w.wake() }
            };
            p.then::<()>(move |v| { land(a, Ok(v)); Ok(Next::Value(())) }, move |e| { land(b, Err(e)); Ok(Next::Value(())) });
        }
        let mut s = self.slot.borrow_mut();
        match s.0.take() { Some(o) => Poll::Ready(o), None => { s.1 = Some(cx.waker().clone()); Poll::Pending } }
    }
}

struct Task { fut: RefCell<Option<Pin<Box<dyn Future<Output = ()>>>>>, queued: Cell<bool> }

fn waker(t: Rc<Task>) -> Waker {
    unsafe fn clone(p: *const ()) -> RawWaker { Rc::increment_strong_count(p as *const Task); RawWaker::new(p, &VTABLE) }
    unsafe fn wake(p: *const ()) { let t = Rc::from_raw(p as *const Task); schedule(t) }
    unsafe fn wake_by_ref(p: *const ()) { Rc::increment_strong_count(p as *const Task); schedule(Rc::from_raw(p as *const Task)) }
    unsafe fn drop(p: *const ()) { core::mem::drop(Rc::from_raw(p as *const Task)) }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
    unsafe { Waker::from_raw(RawWaker::new(Rc::into_raw(t) as *const (), &VTABLE)) }
}
fn schedule(t: Rc<Task>) {
    if t.queued.replace(true) { return }
    queue_microtask(move || {
        t.queued.set(false);
        let w = waker(t.clone());
        let mut cx = Context::from_waker(&w);
        let mut slot = t.fut.borrow_mut();
        if let Some(f) = slot.as_mut() { if f.as_mut().poll(&mut cx).is_ready() { *slot = None } }
    });
}

/// Runs a future on the event loop: polled first on a microtask, then whenever it is woken
pub fn spawn_local(f: impl Future<Output = ()> + 'static) {
    schedule(Rc::new(Task { fut: RefCell::new(Some(Box::pin(f))), queued: Cell::new(false) }))
}

/// A `#[test]` body that awaits: natively, runs the event loop until the future is done; on the web, hands the test
/// runner a promise to wait for (a panic inside fails the test as usual).
pub fn test_async(f: impl Future<Output = ()> + 'static) {
    #[cfg(not(limonite))]
    {
        let done = Rc::new(Cell::new(false));
        let d = done.clone();
        spawn_local(async move { f.await; d.set(true) });
        crate::event_loop::run();
        assert!(done.get(), "the test's future never finished: nothing was left to run (an await that nothing settles)");
    }
    #[cfg(limonite)]
    {
        #[allow(improper_ctypes)]
        unsafe extern "C" { #[link_name = "js:= $testPending()"] fn pending() -> crate::js::Js; #[link_name = "js:= $0()"] fn call(f: crate::js::Js); }
        let resolve = unsafe { pending() };
        spawn_local(async move { f.await; unsafe { call(resolve) } });
    }
}
