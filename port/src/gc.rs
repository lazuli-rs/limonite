//! Natively, port's handle to a traced node: gcmodule's `Cc`, made safe to drop during thread teardown.
//!
//! gcmodule keeps each thread's object space in a thread-local with a destructor. A thread-local that registered
//! before it (touched before the thread's first traced object) is destroyed after it, and a `Value` it holds
//! would then unlink its node from the freed space (a use-after-free). So port registers a sentinel after the
//! space, destroyed before it: the sentinel runs the thread's last collection while the space is alive, then
//! marks the thread torn down, and from then on a dropped handle is forgotten, never touching the space. What it
//! held is leaked as the thread ends, as a value in a thread-local without a destructor would be. (Each node still
//! alive then is held from outside the space, so the space's own last collection frees nothing and sees every
//! count it expects.)
use gcmodule::{Cc, Trace, Tracer};
use std::cell::Cell;
use std::mem::ManuallyDrop;

#[derive(Clone, Copy, PartialEq)]
enum State { Unset, Live, TornDown }
// (std's thread_local!, not port's: their order against gcmodule's own thread-local is what this relies on; with std's
// pthread keys (Android), the sentinel's key is made before the space's, at its first use, and destroyed first. Port's
// other statics, in port::thread_local!'s table, are then destroyed before the space or after the sentinel: either is safe)
std::thread_local! {
    // (no destructor: readable to the thread's very end)
    static STATE: Cell<State> = const { Cell::new(State::Unset) };
    static SENTINEL: Sentinel = {
        // the space first, so that its destructor is registered before the sentinel's and runs after it
        gcmodule::count_thread_tracked();
        STATE.with(|s| s.set(State::Live));
        Sentinel
    };
}
struct Sentinel;
impl Drop for Sentinel {
    fn drop(&mut self) {
        // (port::thread_local!'s statics, when they share one table (Android): dropped now, while the space is alive)
        #[cfg(any(target_os = "android", port_tls_table))]
        crate::tls::drop_now();
        crate::obj::collect();
        STATE.with(|s| s.set(State::TornDown));
    }
}

pub(crate) struct Gc<T: Trace>(ManuallyDrop<Cc<T>>);
impl<T: Trace> Gc<T> {
    pub(crate) fn new(v: T) -> Gc<T> {
        if STATE.with(|s| s.get()) == State::Unset { SENTINEL.with(|_| ()) }
        Gc(ManuallyDrop::new(Cc::new(v)))
    }
}
impl<T: Trace> Drop for Gc<T> {
    fn drop(&mut self) {
        if STATE.with(|s| s.get()) != State::TornDown {
            // (dropped once, here)
            unsafe { ManuallyDrop::drop(&mut self.0) }
        }
    }
}
impl<T: Trace> Clone for Gc<T> { fn clone(&self) -> Self { Gc(self.0.clone()) } }
impl<T: Trace> core::ops::Deref for Gc<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
impl<T: Trace> Trace for Gc<T> {
    fn trace(&self, t: &mut Tracer) { self.0.trace(t) }
    fn is_type_tracked() -> bool { true }
}
