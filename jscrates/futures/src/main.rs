// wasm-bindgen-futures on the JS event loop: tasks, JsFuture (resolved and rejected), future_to_promise, and a task
// woken twice before it runs, which is polled once. Checked against expected.out (there is no LLVM equivalent).
use js_sys::Promise;
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::{future_to_promise, spawn_local, JsFuture};

unsafe extern "C" {
    #[link_name = "js:= new Promise((r) => setTimeout(() => r($0), $1))"]
    fn later(v: f64, ms: f64) -> Promise;
    #[link_name = "js:= Promise.reject(new Error($0))"]
    fn failing(msg: &str) -> Promise;
    #[link_name = "js:= String($0.message)"]
    fn message(e: &JsValue) -> String;
    #[link_name = "js:= $0.then((v) => console.log(\"js saw\", v), (e) => console.log(\"js saw rejection\", e))"]
    fn js_then(p: &Promise);
}

/// pending the first time; wakes itself twice before returning
struct TwiceWoken(bool, Rc<Cell<u32>>);
impl Future for TwiceWoken {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        self.1.set(self.1.get() + 1);
        if self.0 { return Poll::Ready(()) }
        self.0 = true;
        cx.waker().wake_by_ref();
        cx.waker().clone().wake();
        Poll::Pending
    }
}

fn main() {
    println!("main starts");
    spawn_local(async {
        let v = JsFuture::from(unsafe { later(2.0, 20.0) }).await.unwrap();
        println!("slow got {:?}", v.as_f64());
    });
    spawn_local(async {
        let v = JsFuture::from(unsafe { later(1.0, 5.0) }).await.unwrap();
        println!("fast got {:?}", v.as_f64());
        match JsFuture::from(unsafe { failing("nope") }).await {
            Ok(_) => println!("unexpected"),
            Err(e) => println!("rejected: {}", unsafe { message(&e) }),
        }
    });
    let polls = Rc::new(Cell::new(0));
    let p2 = polls.clone();
    spawn_local(async move {
        TwiceWoken(false, p2.clone()).await;
        println!("twice-woken future polled {} times", p2.get());
    });
    let p = future_to_promise(async {
        let a = JsFuture::from(unsafe { later(20.0, 1.0) }).await?;
        Ok(JsValue::from_f64(a.as_f64().unwrap() + 1.0))
    });
    unsafe { js_then(&p) };
    let r = future_to_promise(async { Err(JsValue::from_str("bad")) });
    unsafe { js_then(&r) };
    spawn_local(async {
        let v = JsFuture::from(Promise::resolve(&JsValue::from_f64(7.0))).await.unwrap();
        println!("resolved {:?}", v.as_f64());
    });
    println!("main returns ({} polls so far)", polls.get());
}
