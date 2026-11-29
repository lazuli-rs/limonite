//! setInterval/clearInterval, unref, and Date.now(), against what Node gives for the same JS. Runs natively (`cargo
//! test`) and compiled to JS (`limonite test`), with the same expectations.
use port::{clear_interval, set_interval, set_timeout, test_async, Date, Interval, Promise};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn sleep(ms: f64) -> Promise<()> { Promise::new(|r| { set_timeout(move || r.resolve(()), ms); }) }

// let n = 0; const i = setInterval(() => { if (++n === 3) clearInterval(i) }, 5)   →  n is 3, and stays 3
#[test]
fn interval_runs_until_cleared() {
    test_async(async {
        let n = Rc::new(Cell::new(0));
        let me: Rc<RefCell<Option<Interval>>> = Rc::new(RefCell::new(None));
        let (c, m) = (n.clone(), me.clone());
        let i = set_interval(move || { c.set(c.get() + 1); if c.get() == 3 { clear_interval(m.borrow().as_ref().unwrap()) } }, 5.0);
        *me.borrow_mut() = Some(i);
        sleep(60.0).await.unwrap();
        assert_eq!(n.get(), 3);
        sleep(30.0).await.unwrap();
        assert_eq!(n.get(), 3);
    })
}

// setInterval(log("i"), 10) cleared after its third run; setTimeout(log("t"), 25)   →  i i t i
#[test]
fn interval_among_timeouts() {
    test_async(async {
        let log = Rc::new(RefCell::new(String::new()));
        let me: Rc<RefCell<Option<Interval>>> = Rc::new(RefCell::new(None));
        let (l, m, runs) = (log.clone(), me.clone(), Rc::new(Cell::new(0)));
        let i = set_interval(move || { l.borrow_mut().push('i'); runs.set(runs.get() + 1); if runs.get() == 3 { clear_interval(m.borrow().as_ref().unwrap()) } }, 10.0);
        *me.borrow_mut() = Some(i);
        let l = log.clone();
        set_timeout(move || l.borrow_mut().push('t'), 25.0);
        sleep(60.0).await.unwrap();
        assert_eq!(log.borrow().as_str(), "iiti");
    })
}

// an unref'd interval runs while something else keeps the loop going, and doesn't keep it going itself:
// setInterval(() => n++, 5).unref(); await sleep(40)   →  n ≥ 3, and the test (natively port::run) still finishes
#[test]
fn unrefed_interval_lets_the_loop_end() {
    test_async(async {
        let n = Rc::new(Cell::new(0));
        let c = n.clone();
        set_interval(move || c.set(c.get() + 1), 5.0).unref();
        sleep(40.0).await.unwrap();
        assert!(n.get() >= 3, "ran {} times", n.get());
    })
}

// setTimeout(() => ran = true, 50).unref(): nothing else to wait for, so the loop ends without it
#[test]
fn unrefed_timeout_lets_the_loop_end() {
    let ran = Rc::new(Cell::new(false));
    let r = ran.clone();
    test_async(async move {
        set_timeout(move || r.set(true), 50.0).unref();
    });
    #[cfg(not(limonite))]
    assert!(!ran.get());
}

// Date.now(): whole milliseconds since the epoch, later after a wait
#[test]
fn date_now() {
    test_async(async {
        let a = Date::now();
        assert!(a > 1.7e12 && a.fract() == 0.0, "{a}");
        sleep(5.0).await.unwrap();
        let b = Date::now();
        assert!(b >= a + 1.0, "{a} {b}");
    })
}
