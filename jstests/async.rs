// #[js::async_fn]: JS async functions written in Rust. Checked against async.out (there is no LLVM equivalent).
use js::{JsValue, Promise};
use std::cell::RefCell;
use std::rc::Rc;

unsafe extern "C" {
    #[link_name = "js:= new Promise((r) => setTimeout(() => r($0), $1))"]
    safe fn later(v: u32, ms: u32) -> JsValue;
    #[link_name = "js:= Promise.reject(new Error($0))"]
    safe fn failing(msg: &str) -> JsValue;
    #[link_name = "js:= String($0.message)"]
    safe fn message(e: JsValue) -> String;
    #[link_name = "js:= queueMicrotask($0)"]
    safe fn microtask(f: JsValue);
}

type Log = Rc<RefCell<Vec<String>>>;
fn say(log: &Log, s: String) { println!("{s}"); log.borrow_mut().push(s) }

#[js::async_fn]
async fn worker(name: &'static str, ms: u32, log: Log) -> u32 {
    say(&log, format!("{name} start"));
    let v: u32 = Promise::from_js(later(ms, ms)).await;
    say(&log, format!("{name} woke after {v}"));
    let w: u32 = Promise::from_js(later(1, 0)).await;
    say(&log, format!("{name} done"));
    v + w
}

#[js::async_fn]
async fn both(log: Log) -> u32 {
    // started together, so they interleave; each returns a Promise at once
    let a = worker("slow", 30, log.clone());
    let b = worker("fast", 10, log.clone());
    say(&log, "both started".into());
    let (x, y) = (a.await, b.await);
    x + y
}

#[js::async_fn]
async fn rejected() -> String {
    match Promise::<u32>::from_js(failing("nope")).settled().await.into_result() {
        Ok(v) => format!("ok {v}"),
        Err(e) => format!("err {}", message(e)),
    }
}

struct Noisy(&'static str);
impl Drop for Noisy { fn drop(&mut self) { println!("drop {}", self.0) } }

#[js::async_fn]
async fn drops() {
    let _a = Noisy("a");
    {
        let _b = Noisy("b");
        let _: u32 = Promise::from_js(later(0, 1)).await;
        println!("after first await");
    }
    let _: u32 = Promise::from_js(later(0, 1)).await;
    println!("end of drops");
}

// a borrow held across an await while another task wants it: RefCell refuses, loudly
#[js::async_fn]
async fn holder(cell: Rc<RefCell<u32>>) {
    let mut g = cell.borrow_mut();
    *g += 1;
    let _: u32 = Promise::from_js(later(0, 5)).await;
    *g += 1;
}
#[js::async_fn]
async fn intruder(cell: Rc<RefCell<u32>>) -> String {
    let _: u32 = Promise::from_js(later(0, 1)).await;
    match cell.try_borrow_mut() { Ok(_) => "got it".into(), Err(_) => "busy".into() }
}

#[js::async_fn]
async fn panics(n: u32) -> u32 {
    let _: u32 = Promise::from_js(later(0, 1)).await;
    if n > 2 { panic!("too big: {n}") }
    n
}

#[js::async_fn]
async fn generic<T: std::fmt::Debug + 'static>(x: T, n: usize) -> String {
    let _: u32 = Promise::from_js(later(0, 0)).await;
    format!("{x:?} x{n}")
}

#[js::async_fn]
async fn run() {
    let log: Log = Rc::new(RefCell::new(vec![]));
    let total = both(log.clone()).await;
    println!("total {total}, {} lines logged", log.borrow().len());

    println!("{}", rejected().await);
    drops().await;

    let cell = Rc::new(RefCell::new(0));
    let h = holder(cell.clone());
    println!("intruder: {}", intruder(cell.clone()).await);
    h.await;
    println!("cell {}", cell.borrow());

    match panics(5).settled().await.into_result() { Ok(v) => println!("ok {v}"), Err(e) => println!("panic rejected: {}", message(e)) }
    println!("{}", panics(2).await);
    println!("{}", generic(vec![1, 2], 3).await);
    println!("{}", generic("s", 1).await);
}

fn main() {
    println!("main start");
    microtask(js::closure0(|| println!("microtask")));
    let p = run();
    let _ = p;
    println!("main end");
}
