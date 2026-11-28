//! limonite drop-in for `wasm-bindgen-test`. `limonite test` runs a crate's tests with libtest's own runner under node, so
//! `#[wasm_bindgen_test]` is `#[test]`, the configuration macro says nothing, and console output is standard output.
//! An `async` test is run by a small executor: it works when the future finishes without the JS event loop (Rust
//! futures, channels, `async` blocks), and fails with a message saying so when it waits for a Promise or a timer.

pub use limonite_wbt_macro::wasm_bindgen_test;

/// `wasm_bindgen_test_configure!(run_in_browser)` and the like: where tests run is decided by `limonite test`.
#[macro_export]
macro_rules! wasm_bindgen_test_configure {
    ($($t:tt)*) => {};
}

#[macro_export]
macro_rules! console_log {
    ($($t:tt)*) => { ::std::println!($($t)*) };
}

#[macro_export]
macro_rules! console_error {
    ($($t:tt)*) => { ::std::eprintln!($($t)*) };
}

#[doc(hidden)]
pub mod __limonite {
    use core::future::Future;
    use core::pin::pin;
    use core::task::{Context, Poll, Waker};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::task::Wake;

    struct Woken(AtomicBool);
    impl Wake for Woken {
        fn wake(self: Arc<Self>) { self.0.store(true, Ordering::SeqCst) }
    }

    /// Polls `f` until it is ready. Between polls only the future itself can make progress (a test binary runs to
    /// the end without giving the JS event loop a turn), so a poll that returns Pending without waking it means it
    /// waits for the event loop: that fails at once instead of hanging.
    pub fn block_on<F: Future>(f: F) -> F::Output {
        let woken = Arc::new(Woken(AtomicBool::new(false)));
        let waker = Waker::from(woken.clone());
        let mut cx = Context::from_waker(&waker);
        let mut f = pin!(f);
        loop {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return v }
            if !woken.0.swap(false, Ordering::SeqCst) {
                panic!("limonite: this async test waits for something only the JS event loop can deliver (a Promise or a timer); such tests are not supported yet")
            }
        }
    }
}
