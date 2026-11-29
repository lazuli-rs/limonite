// port::thread_local!: std's syntax and LocalKey API; on Android (or with `--cfg port_tls_table`), every static in one
// per-thread table behind one pthread key (src/tls.rs)
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

static DROPS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static INITS: AtomicUsize = AtomicUsize::new(0);

struct Noisy(&'static str);
impl Drop for Noisy {
    fn drop(&mut self) {
        DROPS.lock().unwrap().push(self.0.to_string());
        // (a destructor using another static: alive, or initialized again and dropped in turn)
        if self.0 == "b" { LATE.with(|l| l.set(l.get() + 1)); A_COUNTER.with(|c| c.set(c.get() + 1)) }
    }
}

port::thread_local! {
    static A_COUNTER: Cell<u32> = const { Cell::new(0) };
    static B: RefCell<Vec<u32>> = RefCell::new(vec![1, 2]);
    #[allow(unused)]
    pub(crate) static LAZY: u64 = { INITS.fetch_add(1, Ordering::SeqCst); 42 };
    static NA: Noisy = Noisy("a");
    static NB: Noisy = Noisy("b");
    static LATE: Cell<u32> = Cell::new(0);
    static NC: Noisy = Noisy("c")
}
port::thread_local!(static ONE: Cell<i8> = Cell::new(-1));

// a new thread natively; on the web (no threads), this one
fn on_thread<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
    #[cfg(not(limonite))]
    return std::thread::spawn(f).join().unwrap();
    #[cfg(limonite)]
    return f();
}

fn key_of<T>(k: &'static port::LocalKey<T>) -> &'static port::LocalKey<T> { k }

#[test]
fn api() {
    on_thread(|| {
        assert_eq!(A_COUNTER.get(), 0);
        A_COUNTER.set(5);
        assert_eq!(A_COUNTER.replace(7), 5);
        assert_eq!(A_COUNTER.take(), 7);
        B.with_borrow_mut(|v| v.push(3));
        assert_eq!(B.with_borrow(|v| v.clone()), vec![1, 2, 3]);
        assert_eq!(B.replace(vec![9]), vec![1, 2, 3]);
        assert_eq!(B.take(), vec![9]);
        B.set(vec![4]);
        assert_eq!(B.with(|b| b.borrow().len()), 1);
        assert_eq!(ONE.get(), -1);
        assert_eq!(key_of(&ONE).try_with(|c| c.get()), Ok(-1));
        // lazily, once per thread
        let before = INITS.load(Ordering::SeqCst);
        assert_eq!(LAZY.with(|x| *x), 42);
        assert_eq!(LAZY.with(|x| *x), 42);
        assert_eq!(INITS.load(Ordering::SeqCst), before + 1);
        format!("{:?}", ONE)
    });
}

#[cfg(not(limonite))]
#[test]
fn per_thread() {
    A_COUNTER.set(100);
    let t = std::thread::spawn(|| { let v = A_COUNTER.get(); A_COUNTER.set(1); v }).join().unwrap();
    assert_eq!(t, 0);
    assert_eq!(A_COUNTER.get(), 100);
    let ts: Vec<_> = (0..8).map(|i| std::thread::spawn(move || { B.with_borrow_mut(|v| v.push(i)); B.with_borrow(|v| v.iter().sum::<u32>()) })).collect();
    let mut sums: Vec<u32> = ts.into_iter().map(|t| t.join().unwrap()).collect();
    sums.sort();
    assert_eq!(sums, (0..8).map(|i| 3 + i).collect::<Vec<_>>());
}

// (set: the initializer is not run)
port::thread_local!(static SET_FIRST: Cell<u32> = panic!("not run"));

#[test]
fn set_without_init() {
    on_thread(|| { SET_FIRST.set(3); assert_eq!(SET_FIRST.get(), 3) });
}

#[cfg(not(limonite))]
#[test]
fn destructors_at_thread_exit() {
    std::thread::spawn(|| {
        NA.with(|_| ());
        NB.with(|_| ());
        NC.with(|_| ());
    }).join().unwrap();
    // most recently initialized first (std leaves the order unspecified); b's destructor used LATE and A_COUNTER
    let d = DROPS.lock().unwrap().clone();
    for x in ["a", "b", "c"] { assert!(d.iter().any(|y| y == x), "{d:?}") }
    assert_eq!(d.len(), 3, "{d:?}");
}

struct UsesSelf;
impl Drop for UsesSelf {
    fn drop(&mut self) { SELF_KEY.try_with(|_| ()).expect_err("a static used during its own destructor"); }
}
port::thread_local!(static SELF_KEY: UsesSelf = UsesSelf);

#[cfg(not(limonite))]
#[test]
fn access_during_own_destructor() {
    std::thread::spawn(|| SELF_KEY.with(|_| ())).join().unwrap();
}
