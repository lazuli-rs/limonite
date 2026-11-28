// JsStream: a JS async iterator as a Rust Stream, read with StreamExt::next inside a spawned task; a rejection is an
// Err item that ends the stream. Checked against expected.out (no LLVM equivalent).
use futures_util::StreamExt;
use js_sys::AsyncIterator;
use wasm_bindgen_futures::{spawn_local, stream::JsStream};

unsafe extern "C" {
    #[link_name = "js:= (async function* () { yield 1; await new Promise((r) => setTimeout(r, 5)); yield 2; yield \"three\"; })()"]
    fn counting() -> AsyncIterator;
    #[link_name = "js:= (async function* () { yield 1; throw new Error(\"broken\"); })()"]
    fn failing() -> AsyncIterator;
}

fn main() {
    spawn_local(async {
        let mut s = JsStream::from(unsafe { counting() });
        while let Some(item) = s.next().await {
            let v = item.unwrap();
            println!("item {:?} {:?}", v.as_f64(), v.as_string());
        }
        println!("counting ended");
        let mut f = JsStream::from(unsafe { failing() });
        println!("{:?}", f.next().await.map(|r| r.map(|v| v.as_f64())));
        println!("{:?}", f.next().await.map(|r| r.is_err()));
        println!("{:?}", f.next().await.is_none());
    });
    println!("main done");
}
