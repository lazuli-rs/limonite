//! `port::thread_local!`: std's `thread_local!`, with its syntax and its `LocalKey` API, everywhere but Android. On
//! Android, std keeps each thread-local static behind a pthread key of its own (the target has no native TLS in std),
//! and bionic allows 128 keys per process, shared with the system's libraries; a program with hundreds of statics
//! runs out. There every static declared with this macro lives in one per-thread table, behind one pthread key: each
//! static gets an index the first time any thread uses it, from a global counter.
//!
//! As std's: the initializer runs lazily, on a thread's first use (`const { .. }` initializers too, which std may
//! run at compile time; they have no side effects, so nothing can tell); values are dropped when their thread exits
//! (not the main thread's, as with std's keys on Android), most recently initialized first, and a static used during
//! or after its own destructor gives `AccessError` (`with` panics with std's message). Values whose destructors use
//! other statics see them still alive, or initialize them again; those are dropped too, before the thread is done. A
//! value without a destructor (`Cell<u32>`) stays readable until the table is freed, the last thing at thread exit.
//! (`--cfg port_tls_table` uses the table on any unix target, for port's own tests.)

#[cfg(not(any(target_os = "android", port_tls_table)))]
pub use std::thread::{AccessError, LocalKey};

#[cfg(any(target_os = "android", port_tls_table))]
pub use table::{AccessError, LocalKey};
#[cfg(any(target_os = "android", port_tls_table))]
pub(crate) use table::drop_now;

/// std's `thread_local!` (docs/PORTABLE.md): `static NAME: T = init;` or `= const { init };`, with attributes and
/// visibility, any number of them
#[cfg(not(any(target_os = "android", port_tls_table)))]
#[macro_export]
macro_rules! thread_local {
    ($($t:tt)*) => { ::std::thread_local! { $($t)* } };
}

/// std's `thread_local!`, every static in one per-thread table behind one pthread key (port's tls.rs)
#[cfg(any(target_os = "android", port_tls_table))]
#[macro_export]
macro_rules! thread_local {
    () => {};
    ($(#[$a:meta])* $v:vis static $n:ident: $t:ty = const $init:block; $($rest:tt)*) => {
        $crate::thread_local!(@one $(#[$a])* $v $n, $t, $init);
        $crate::thread_local!($($rest)*);
    };
    ($(#[$a:meta])* $v:vis static $n:ident: $t:ty = const $init:block) => {
        $crate::thread_local!(@one $(#[$a])* $v $n, $t, $init);
    };
    ($(#[$a:meta])* $v:vis static $n:ident: $t:ty = $init:expr; $($rest:tt)*) => {
        $crate::thread_local!(@one $(#[$a])* $v $n, $t, $init);
        $crate::thread_local!($($rest)*);
    };
    ($(#[$a:meta])* $v:vis static $n:ident: $t:ty = $init:expr) => {
        $crate::thread_local!(@one $(#[$a])* $v $n, $t, $init);
    };
    (@one $(#[$a:meta])* $v:vis $n:ident, $t:ty, $init:expr) => {
        $(#[$a])* $v static $n: $crate::LocalKey<$t> = $crate::LocalKey::__new({
            #[allow(unused_braces)]
            fn __init() -> $t { $init }
            __init
        });
    };
}

#[cfg(any(target_os = "android", port_tls_table))]
mod table {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use std::fmt;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::OnceLock;

    /// std's `AccessError`: the static was used during or after its destructor
    #[non_exhaustive]
    #[derive(Clone, Copy, Eq, PartialEq)]
    pub struct AccessError;
    impl fmt::Debug for AccessError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_struct("AccessError").finish() }
    }
    impl fmt::Display for AccessError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Display::fmt("already destroyed", f) }
    }
    impl std::error::Error for AccessError {}

    /// A static declared with `port::thread_local!`: std's `LocalKey` API
    pub struct LocalKey<T: 'static> {
        /// its index in every thread's table, plus one; 0 until a thread first uses it
        id: AtomicUsize,
        init: fn() -> T,
    }
    impl<T: 'static> fmt::Debug for LocalKey<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_struct("LocalKey").finish_non_exhaustive() }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State { Uninit, Alive, Destroyed }
    struct Slot { ptr: *mut (), drop: unsafe fn(*mut ()), state: State }
    /// One thread's values, by index, and the order those with a destructor were initialized in
    #[derive(Default)]
    struct Table { slots: Vec<Slot>, order: Vec<usize> }
    unsafe fn drop_box<T>(p: *mut ()) { drop(unsafe { Box::from_raw(p as *mut T) }) }
    unsafe fn no_drop(_: *mut ()) {}

    static NEXT: AtomicUsize = AtomicUsize::new(0);
    static KEY: OnceLock<libc::pthread_key_t> = OnceLock::new();
    /// the key's value once a thread's table is gone: its statics are destroyed
    const GONE: *mut c_void = 1 as *mut c_void;

    fn key() -> libc::pthread_key_t {
        *KEY.get_or_init(|| {
            let mut k: libc::pthread_key_t = 0;
            if unsafe { libc::pthread_key_create(&mut k, Some(destroy)) } != 0 { panic!("port::thread_local!: no pthread key left for the table") }
            k
        })
    }
    /// This thread's table (made on first use), or `AccessError` once it is gone
    fn table() -> Result<*mut Table, AccessError> {
        let k = key();
        let p = unsafe { libc::pthread_getspecific(k) };
        if p == GONE { return Err(AccessError) }
        if !p.is_null() { return Ok(p as *mut Table) }
        let t = Box::into_raw(Box::<Table>::default());
        unsafe { libc::pthread_setspecific(k, t as *const c_void) };
        Ok(t)
    }
    /// At thread exit: every value dropped, most recently initialized first, the table kept reachable meanwhile (a
    /// destructor may use another static, alive or initialized again, then dropped in turn); then marked gone
    unsafe extern "C" fn destroy(p: *mut c_void) {
        let k = key();
        // (gone: kept so, for destructors of other keys run after this; pthread calls again, a few rounds at most)
        if p == GONE { unsafe { libc::pthread_setspecific(k, GONE) }; return }
        let t = p as *mut Table;
        unsafe { libc::pthread_setspecific(k, p) };
        unsafe { drop_values(t) };
        // (then the values without a destructor, readable until now: their memory)
        unsafe { libc::pthread_setspecific(k, GONE) };
        let tb = unsafe { Box::from_raw(t) };
        for s in &tb.slots { if s.state == State::Alive { unsafe { (s.drop)(s.ptr) } } }
    }
    /// Every value with a destructor dropped, most recently initialized first (and those initialized meanwhile)
    unsafe fn drop_values(t: *mut Table) {
        loop {
            // (no reference into the table is held while a value's destructor runs: it may use the table)
            let next = unsafe {
                let tb = &mut *t;
                match tb.order.pop() {
                    None => None,
                    Some(i) => {
                        let s = &mut tb.slots[i];
                        s.state = State::Destroyed;
                        Some((s.ptr, s.drop))
                    }
                }
            };
            let Some((ptr, d)) = next else { break };
            unsafe { d(ptr) };
        }
    }
    /// This thread's values dropped now, ahead of the table's key (crate::gc's sentinel, before gcmodule's object
    /// space is destroyed: values that hold traced nodes must be dropped while it is alive, whatever the order of the
    /// thread's pthread keys). A static used afterwards is destroyed (`AccessError`), or initialized again if it was
    /// never used, and dropped with the table.
    #[cfg_attr(limonite, allow(dead_code))]
    pub(crate) fn drop_now() {
        let k = key();
        let p = unsafe { libc::pthread_getspecific(k) };
        if p.is_null() || p == GONE { return }
        unsafe { drop_values(p as *mut Table) }
    }

    impl<T: 'static> LocalKey<T> {
        #[doc(hidden)]
        pub const fn __new(init: fn() -> T) -> Self { LocalKey { id: AtomicUsize::new(0), init } }
        fn index(&self) -> usize {
            let i = self.id.load(Ordering::Acquire);
            if i != 0 { return i - 1 }
            let n = NEXT.fetch_add(1, Ordering::Relaxed) + 1;
            match self.id.compare_exchange(0, n, Ordering::AcqRel, Ordering::Acquire) { Ok(_) => n - 1, Err(other) => other - 1 }
        }
        /// The value's place, initialized with `given` if there is one and it wasn't yet (else by the initializer);
        /// `given` back when the value was there already
        fn place(&'static self, given: Option<T>) -> Result<(*const T, Option<T>), AccessError> {
            let i = self.index();
            let look = |t: *mut Table| unsafe {
                let tb = &mut *t;
                if tb.slots.len() <= i { tb.slots.resize_with(i + 1, || Slot { ptr: std::ptr::null_mut(), drop: no_drop, state: State::Uninit }) }
                (tb.slots[i].state, tb.slots[i].ptr as *const T)
            };
            match look(table()?) {
                (State::Alive, p) => return Ok((p, given)),
                (State::Destroyed, _) => return Err(AccessError),
                (State::Uninit, _) => {}
            }
            // (the initializer runs with nothing of the table borrowed: it may use other statics, or this one)
            let v = match given { Some(v) => v, None => (self.init)() };
            let t = table()?;
            match look(t) {
                // (initialized meanwhile, by its own initializer: that value stays)
                (State::Alive, p) => { drop(v); return Ok((p, None)) }
                (State::Destroyed, _) => { drop(v); return Err(AccessError) }
                (State::Uninit, _) => {}
            }
            let p = Box::into_raw(Box::new(v));
            unsafe {
                let tb = &mut *t;
                tb.slots[i] = Slot { ptr: p as *mut (), drop: drop_box::<T>, state: State::Alive };
                if std::mem::needs_drop::<T>() { tb.order.push(i) }
            }
            Ok((p, None))
        }
        /// std's `LocalKey::with`: panics if the value's destructor is running or has run
        pub fn with<F: FnOnce(&T) -> R, R>(&'static self, f: F) -> R {
            match self.try_with(f) { Ok(r) => r, Err(e) => panic!("cannot access a Thread Local Storage value during or after destruction: {e:?}") }
        }
        pub fn try_with<F: FnOnce(&T) -> R, R>(&'static self, f: F) -> Result<R, AccessError> {
            let (p, _) = self.place(None)?;
            Ok(f(unsafe { &*p }))
        }
        fn set_with(&'static self, v: T, set: impl FnOnce(&T, T)) {
            match self.place(Some(v)) {
                Ok((p, Some(v))) => set(unsafe { &*p }, v),
                Ok((_, None)) => {}
                Err(e) => panic!("cannot access a Thread Local Storage value during or after destruction: {e:?}"),
            }
        }
    }
    impl<T: 'static> LocalKey<Cell<T>> {
        /// Sets the value, or initializes it with this one without running the initializer
        pub fn set(&'static self, value: T) { self.set_with(Cell::new(value), |c, v| c.set(v.into_inner())) }
        pub fn get(&'static self) -> T where T: Copy { self.with(Cell::get) }
        pub fn take(&'static self) -> T where T: Default { self.with(Cell::take) }
        pub fn replace(&'static self, value: T) -> T { self.with(|c| c.replace(value)) }
    }
    impl<T: 'static> LocalKey<RefCell<T>> {
        pub fn with_borrow<F: FnOnce(&T) -> R, R>(&'static self, f: F) -> R { self.with(|c| f(&c.borrow())) }
        pub fn with_borrow_mut<F: FnOnce(&mut T) -> R, R>(&'static self, f: F) -> R { self.with(|c| f(&mut c.borrow_mut())) }
        /// Sets the value, or initializes it with this one without running the initializer
        pub fn set(&'static self, value: T) { self.set_with(RefCell::new(value), |c, v| *c.borrow_mut() = v.into_inner()) }
        pub fn take(&'static self) -> T where T: Default { self.with(|c| c.take()) }
        pub fn replace(&'static self, value: T) -> T { self.with(|c| c.replace(value)) }
    }
}
