//! Microtask and timer order, against what Node gives for the same JS (each test quotes the JS and Node's output).
//! Runs natively (`cargo test`) and compiled to JS (`limonite test`), with the same expectations.
use port::{queue_microtask, set_timeout, test_async, Next, Promise, Thrown};
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;
fn log() -> Log { Rc::new(RefCell::new(vec![])) }
fn say(l: &Log, s: &str) { l.borrow_mut().push(s.to_string()) }
/// a promise that resolves after `ms` (the tests wait for everything else to finish)
fn sleep(ms: f64) -> Promise<()> { Promise::new(|r| { set_timeout(move || r.resolve(()), ms); }) }
/// runs `f`, waits, and compares what it logged
fn check(want: &'static str, f: impl FnOnce(Log) + 'static) {
    test_async(async move {
        let l = log();
        f(l.clone());
        sleep(20.0).await.unwrap();
        assert_eq!(l.borrow().join(" "), want);
    })
}
/// `.then(() => log(s))`
fn step(p: &Promise<()>, l: &Log, s: &'static str) -> Promise<()> { let l = l.clone(); p.then_ok(move |_| { say(&l, s); Ok(Next::Value(())) }) }
/// `Promise.resolve().then(() => log("a")).then(() => log("b"))...`
fn chain(l: &Log, names: &[&'static str]) { let mut p = Promise::resolve(()); for n in names { p = step(&p, l, n) } }

// log("start"); setTimeout(() => log("timeout"), 0); Promise.resolve().then(() => log("then1")).then(() => log("then2"));
// queueMicrotask(() => log("micro")); log("end");
#[test]
fn basic() {
    check("start end then1 micro then2 timeout", |l| {
        say(&l, "start");
        let t = l.clone();
        set_timeout(move || say(&t, "timeout"), 0.0);
        chain(&l, &["then1", "then2"]);
        let m = l.clone();
        queue_microtask(move || say(&m, "micro"));
        say(&l, "end");
    })
}

// const p = new Promise((r) => r(Promise.resolve(1))); p.then((v) => log("p" + v)); chain a b c d
#[test]
fn resolve_with_promise() {
    check("a b p1 c d", |l| {
        let p: Promise<i32> = Promise::new(|r| r.resolve_promise(Promise::resolve(1)));
        let k = l.clone();
        p.then_ok(move |v| { say(&k, &format!("p{v}")); Ok(Next::Value(())) });
        chain(&l, &["a", "b", "c", "d"]);
    })
}

// Promise.resolve().then(() => Promise.resolve(2)).then((v) => log("x" + v)); chain a b c d e
#[test]
fn return_promise_from_then() {
    check("a b c x2 d e", |l| {
        let k = l.clone();
        Promise::resolve(()).then_ok(|_| Ok(Next::Promise(Promise::resolve(2)))).then_ok(move |v: i32| { say(&k, &format!("x{v}")); Ok(Next::Value(())) });
        chain(&l, &["a", "b", "c", "d", "e"]);
    })
}

// Promise.reject("boom").then(() => log("never")).catch((e) => log("caught-" + e)); chain a b c
#[test]
fn reject_pass_through() {
    check("a caught-boom b c", |l| {
        let (k, n) = (l.clone(), l.clone());
        Promise::<()>::reject(Thrown::new("boom"))
            .then_ok(move |_| { say(&n, "never"); Ok(Next::Value(())) })
            .catch(move |e| { say(&k, &format!("caught-{}", e.downcast_ref::<&str>().unwrap())); Ok(Next::Value(())) });
        chain(&l, &["a", "b", "c"]);
    })
}

// Promise.resolve(7).finally(() => log("fin")).then((v) => log("v" + v)); chain a b c d e
#[test]
fn finally() {
    check("fin a b c v7 d e", |l| {
        let (f, k) = (l.clone(), l.clone());
        Promise::resolve(7).finally(move || say(&f, "fin")).then_ok(move |v| { say(&k, &format!("v{v}")); Ok(Next::Value(())) });
        chain(&l, &["a", "b", "c", "d", "e"]);
    })
}

// Promise.resolve(1).then(() => { throw "e1"; }).then(() => log("never"), (e) => log("r-" + e));
#[test]
fn throw_in_then() {
    check("r-e1", |l| {
        let (a, b) = (l.clone(), l.clone());
        Promise::resolve(1).then_ok(|_| Err::<Next<()>, _>(Thrown::new("e1")))
            .then(move |_| { say(&a, "never"); Ok(Next::Value(())) }, move |e| { say(&b, &format!("r-{}", e.downcast_ref::<&str>().unwrap())); Ok(Next::Value(())) });
    })
}

// setTimeout(() => log("t2"), 2); setTimeout(() => { log("t1"); Promise.resolve().then(() => log("t1-micro")); }, 1);
// setTimeout(() => log("t1b"), 1);
#[test]
fn timers_order() {
    check("t1 t1-micro t1b t2", |l| {
        let (a, b, c) = (l.clone(), l.clone(), l.clone());
        set_timeout(move || say(&a, "t2"), 2.0);
        set_timeout(move || { say(&b, "t1"); let b2 = b.clone(); step(&Promise::resolve(()), &b2, "t1-micro"); }, 1.0);
        set_timeout(move || say(&c, "t1b"), 1.0);
    })
}

// new Promise((res) => { log("exec"); res(1); log("after-res"); }).then((v) => log("then" + v)); log("sync-end");
#[test]
fn executor_sync() {
    check("exec after-res sync-end then1", |l| {
        let k = l.clone();
        Promise::new(|r| { say(&l, "exec"); r.resolve(1); say(&l, "after-res"); })
            .then_ok(move |v| { say(&k, &format!("then{v}")); Ok(Next::Value(())) });
        say(&l, "sync-end");
    })
}

// new Promise((res, rej) => { res(1); res(2); rej(3); }).then((v) => log("v" + v), (e) => log("e" + e));
#[test]
fn resolve_twice() {
    check("v1", |l| {
        let (a, b) = (l.clone(), l.clone());
        Promise::new(|r| { r.resolve(1); r.resolve(2); r.reject(Thrown::new(3)); })
            .then(move |v| { say(&a, &format!("v{v}")); Ok(Next::Value(())) }, move |_| { say(&b, "e3"); Ok(Next::Value(())) });
    })
}

/// a thrown value keeps its identity through a promise
#[test]
fn thrown_identity() {
    test_async(async {
        let e = Thrown::new(String::from("boom"));
        let got = Promise::<()>::reject(e.clone()).then_ok(|_| Ok(Next::Value(()))).await.unwrap_err();
        assert!(got.same(&e));
        assert_eq!(got.downcast_ref::<String>().unwrap(), "boom");
    })
}

/// a panic inside an async test fails it as a panic, on both targets
#[test]
#[should_panic(expected = "inside a microtask")]
fn panic_in_async_test() {
    test_async(async {
        sleep(1.0).await.unwrap();
        panic!("inside a microtask");
    })
}

/// (natively) a host's step: microtasks and due timers run, a later timer waits and is reported; the waker hears
/// queued work. On the web the browser runs the loop, so this is native only.
#[cfg(not(limonite))]
#[test]
fn host_steps() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    let log = Rc::new(RefCell::new(Vec::<&str>::new()));
    let wakes = Rc::new(Cell::new(0));
    let w = wakes.clone();
    port::set_waker(move || w.set(w.get() + 1));
    let (l1, l2, l3) = (log.clone(), log.clone(), log.clone());
    port::set_timeout(move || l1.borrow_mut().push("later"), 200.0);
    port::set_timeout(move || { l2.borrow_mut().push("soon"); let l = l2.clone(); port::queue_microtask(move || l.borrow_mut().push("soon's microtask")) }, 1.0);
    port::queue_microtask(move || l3.borrow_mut().push("microtask"));
    assert_eq!(wakes.get(), 3, "each queued job wakes the host");
    std::thread::sleep(std::time::Duration::from_millis(5));
    let next = port::run_ready().expect("the 200 ms timer is still set");
    assert_eq!(*log.borrow(), ["microtask", "soon", "soon's microtask"]);
    assert!(next.as_millis() > 100 && next.as_millis() <= 200, "next timer in {next:?}");
    std::thread::sleep(next);
    assert!(port::run_ready().is_none(), "nothing left");
    assert_eq!(log.borrow().last(), Some(&"later"));
    port::set_waker(|| {});
}
