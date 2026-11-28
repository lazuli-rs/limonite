// a panic in a wasm-bindgen-futures task ends the program (exit code 101), as panic = "abort" does: later tasks never run
use js_sys::Promise;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::{spawn_local, JsFuture};
fn main() {
    spawn_local(async {
        let _ = JsFuture::from(Promise::resolve(&JsValue::from_f64(1.0))).await;
        println!("first task, about to panic");
        let v: Vec<u32> = vec![];
        println!("{}", v[3]);
    });
    spawn_local(async {
        let _ = JsFuture::from(Promise::resolve(&JsValue::from_f64(1.0))).await;
        let _ = JsFuture::from(Promise::resolve(&JsValue::from_f64(1.0))).await;
        println!("second task should not print");
    });
    println!("main done");
}
