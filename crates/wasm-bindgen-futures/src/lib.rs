//! limonite drop-in for `wasm-bindgen-futures` 0.4: Rust futures run on the JS event loop, and JS Promises are
//! futures. Covered: `spawn_local`, `JsFuture`, `future_to_promise`, and `stream::JsStream` (feature
//! `futures-core-03-stream`). See crates/README.md.
//!
//! Each spawned future is a task. Waking it queues one poll with `queueMicrotask` (waking it again before that poll
//! runs does nothing). A `JsFuture` attaches `.then` handlers to its Promise when it is made; they store the outcome and
//! wake the task waiting for it. A panic in a task ends the program, as `panic = "abort"` does natively.
// (an extern block here is a JS template, typed by each declaration: `str`, `String` and one template declared with two
// signatures are what it means, not FFI mistakes)
#![allow(improper_ctypes, clashing_extern_declarations)]
use std::cell::{Cell, RefCell};
use std::fmt;
use std::future::Future;
use std::mem::ManuallyDrop;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

pub use js_sys;
pub use wasm_bindgen;
use js_sys::Promise;
use wasm_bindgen::{JsCast, JsValue};

// a Rust closure as a JS function (the backend's intrinsics)
#[unsafe(link_section = "js:closure0")]
fn closure0<R, F: FnMut() -> R + 'static>(_f: F) -> JsValue { unreachable!() }
#[unsafe(link_section = "js:closure1")]
fn closure1<A, R, F: FnMut(A) -> R + 'static>(_f: F) -> JsValue { unreachable!() }

unsafe extern "C" {
    /// one poll of a task, from the microtask queue (the runtime turns a panic into the end of the program)
    #[link_name = "js:#$queueTask"]
    fn schedule(f: JsValue);
    #[link_name = "js:.then"]
    fn then2(p: &JsValue, ok: JsValue, err: JsValue) -> JsValue;
    /// a new Promise and the functions that settle it
    #[link_name = "js:= (() => { let r, j; const p = new Promise((a, b) => { r = a; j = b; }); return { p, r, j }; })()"]
    fn deferred() -> JsValue;
    #[link_name = "js:get.p"]
    fn deferred_promise(d: &JsValue) -> JsValue;
    #[link_name = "js:get.r"]
    fn deferred_resolve(d: &JsValue) -> JsValue;
    #[link_name = "js:get.j"]
    fn deferred_reject(d: &JsValue) -> JsValue;
    #[link_name = "js:= $0($1)"]
    fn call1(f: &JsValue, a: JsValue);
}

struct Task {
    future: RefCell<Option<Pin<Box<dyn Future<Output = ()>>>>>,
    queued: Cell<bool>,
}

impl Task {
    fn wake(self: &Rc<Self>) {
        if self.queued.replace(true) { return }
        let t = self.clone();
        unsafe { schedule(closure0(move || t.run())) }
    }
    fn run(self: &Rc<Self>) {
        self.queued.set(false);
        let waker = unsafe { Waker::from_raw(raw_waker(self.clone())) };
        let mut cx = Context::from_waker(&waker);
        let mut slot = self.future.borrow_mut();
        let done = match slot.as_mut() { Some(f) => f.as_mut().poll(&mut cx).is_ready(), None => false };
        if done { *slot = None }
    }
}

// wakers over Rc<Task>: there is one thread
static VTABLE: RawWakerVTable = RawWakerVTable::new(clone_raw, wake_raw, wake_by_ref_raw, drop_raw);
fn raw_waker(t: Rc<Task>) -> RawWaker { RawWaker::new(Rc::into_raw(t) as *const (), &VTABLE) }
unsafe fn clone_raw(p: *const ()) -> RawWaker { let t = ManuallyDrop::new(unsafe { Rc::from_raw(p as *const Task) }); raw_waker((*t).clone()) }
unsafe fn wake_raw(p: *const ()) { let t = unsafe { Rc::from_raw(p as *const Task) }; t.wake() }
unsafe fn wake_by_ref_raw(p: *const ()) { let t = ManuallyDrop::new(unsafe { Rc::from_raw(p as *const Task) }); t.wake() }
unsafe fn drop_raw(p: *const ()) { drop(unsafe { Rc::from_raw(p as *const Task) }) }

/// Runs a future on the JS event loop. It is first polled from the microtask queue, not before this returns.
pub fn spawn_local<F: Future<Output = ()> + 'static>(future: F) {
    let t = Rc::new(Task { future: RefCell::new(Some(Box::pin(future))), queued: Cell::new(false) });
    t.wake();
}

struct Shared { result: Option<Result<JsValue, JsValue>>, waker: Option<Waker> }

/// A JS Promise as a Rust future: `Ok` with the value it resolves to, or `Err` with the reason it is rejected for.
pub struct JsFuture { shared: Rc<RefCell<Shared>> }

impl fmt::Debug for JsFuture { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "JsFuture {{ ... }}") } }

fn settle(s: &Rc<RefCell<Shared>>, r: Result<JsValue, JsValue>) {
    let w = { let mut st = s.borrow_mut(); st.result = Some(r); st.waker.take() };
    if let Some(w) = w { w.wake() }
}

impl From<Promise> for JsFuture {
    fn from(p: Promise) -> JsFuture {
        let shared = Rc::new(RefCell::new(Shared { result: None, waker: None }));
        let (a, b) = (shared.clone(), shared.clone());
        let ok = closure1(move |v: JsValue| settle(&a, Ok(v)));
        let err = closure1(move |e: JsValue| settle(&b, Err(e)));
        unsafe { then2(p.as_ref(), ok, err) };
        JsFuture { shared }
    }
}

impl Future for JsFuture {
    type Output = Result<JsValue, JsValue>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut st = self.shared.borrow_mut();
        if let Some(r) = st.result.take() { return Poll::Ready(r) }
        st.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

/// A Rust future as a JS Promise, which it resolves with its `Ok` value or rejects with its `Err` value. The future
/// starts running from the microtask queue.
pub fn future_to_promise<F: Future<Output = Result<JsValue, JsValue>> + 'static>(future: F) -> Promise {
    let d = unsafe { deferred() };
    let (p, resolve, reject) = unsafe { (deferred_promise(&d), deferred_resolve(&d), deferred_reject(&d)) };
    spawn_local(async move {
        match future.await { Ok(v) => unsafe { call1(&resolve, v) }, Err(e) => unsafe { call1(&reject, e) } }
    });
    Promise::unchecked_from_js(p)
}

/// A JS async iterator as a Rust `Stream` (feature `futures-core-03-stream`).
#[cfg(feature = "futures-core-03-stream")]
pub mod stream {
    use super::*;
    use futures_core::Stream;
    use js_sys::AsyncIterator;

    unsafe extern "C" {
        #[link_name = "js:get.done"]
        fn done_of(r: &JsValue) -> bool;
        #[link_name = "js:get.value"]
        fn value_of(r: &JsValue) -> JsValue;
    }

    /// Each item is what the iterator's `next()` resolves to (`Ok`), or the reason it was rejected for (`Err`, after
    /// which the stream ends).
    pub struct JsStream { iter: AsyncIterator, next: Option<JsFuture>, done: bool }
    impl fmt::Debug for JsStream { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("JsStream { .. }") } }
    impl From<AsyncIterator> for JsStream { fn from(iter: AsyncIterator) -> JsStream { JsStream { iter, next: None, done: false } } }

    impl Stream for JsStream {
        type Item = Result<JsValue, JsValue>;
        fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            if self.done { return Poll::Ready(None) }
            if self.next.is_none() {
                match self.iter.next() {
                    Ok(p) => self.next = Some(JsFuture::from(p)),
                    Err(e) => { self.done = true; return Poll::Ready(Some(Err(e))) }
                }
            }
            let Some(f) = self.next.as_mut() else { unreachable!() };
            match Pin::new(f).poll(cx) {
                Poll::Pending => Poll::Pending,
                Poll::Ready(r) => {
                    self.next = None;
                    match r {
                        Ok(r) => if unsafe { done_of(&r) } { self.done = true; Poll::Ready(None) } else { Poll::Ready(Some(Ok(unsafe { value_of(&r) }))) },
                        Err(e) => { self.done = true; Poll::Ready(Some(Err(e))) }
                    }
                }
            }
        }
    }
}
