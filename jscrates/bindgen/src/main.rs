// #[wasm_bindgen] extern blocks: functions in namespaces, imported classes (constructors, methods, getters, setters,
// static methods), `catch`, `extends`, statics, and JsCast. Checked against expected.out (no LLVM equivalent).
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn log(s: &str);
    #[wasm_bindgen(js_namespace = Math)]
    fn max(a: f64, b: f64) -> f64;
    #[wasm_bindgen(js_namespace = JSON, js_name = stringify)]
    fn json(v: &JsValue) -> String;
    #[wasm_bindgen(js_namespace = JSON, catch)]
    fn parse(s: &str) -> Result<JsValue, JsValue>;

    #[derive(Debug, Clone)]
    type Map;
    #[wasm_bindgen(constructor)]
    fn new() -> Map;
    #[wasm_bindgen(method)]
    fn set(this: &Map, k: &str, v: f64) -> Map;
    #[wasm_bindgen(method)]
    fn get(this: &Map, k: &str) -> Option<f64>;
    #[wasm_bindgen(method, js_name = has)]
    fn contains(this: &Map, k: &str) -> bool;
    #[wasm_bindgen(method, getter)]
    fn size(this: &Map) -> u32;

    type Error;
    #[wasm_bindgen(constructor)]
    fn new(msg: &str) -> Error;
    #[wasm_bindgen(method, getter)]
    fn message(this: &Error) -> String;
    #[wasm_bindgen(method, setter)]
    fn set_message(this: &Error, m: &str);
    #[wasm_bindgen(extends = Error)]
    type RangeError;
    #[wasm_bindgen(constructor)]
    fn new(msg: &str) -> RangeError;

    #[wasm_bindgen(js_name = Date)]
    type JsDate;
    #[wasm_bindgen(static_method_of = JsDate, js_name = UTC)]
    fn utc(y: f64, m: f64, d: f64) -> f64;

    #[wasm_bindgen(thread_local_v2, js_namespace = Number, js_name = MAX_SAFE_INTEGER)]
    static MAX_SAFE: f64;
    #[wasm_bindgen(catch, js_name = decodeURIComponent)]
    fn decode(s: &str) -> Result<String, JsValue>;

    // byte buffers: a slice is a view of the same bytes (written through), a returned typed array a Vec
    #[wasm_bindgen(js_namespace = crypto, js_name = getRandomValues)]
    fn random_fill(buf: &mut [u8]);
    type TextEncoder;
    #[wasm_bindgen(constructor)]
    fn new() -> TextEncoder;
    #[wasm_bindgen(method)]
    fn encode(this: &TextEncoder, s: &str) -> Vec<u8>;
    type TextDecoder;
    #[wasm_bindgen(constructor)]
    fn new() -> TextDecoder;
    #[wasm_bindgen(method, js_name = decode)]
    fn decode_bytes(this: &TextDecoder, b: &[u8]) -> String;
}

fn main() {
    log("hello from an extern block");
    println!("{}", max(3.0, 7.5));
    let m = Map::new();
    m.set("a", 1.0).set("b", 2.5);
    println!("{} {:?} {:?} {} {}", m.size(), m.get("b"), m.get("zz"), m.contains("a"), m.contains("q"));
    let v = parse("{\"x\": [1, 2]}").unwrap();
    println!("{}", json(&v));
    let bad = parse("{nope").unwrap_err();
    println!("parse failed: {}", bad.is_object());
    let e = Error::new("first");
    e.set_message("second");
    println!("{}", e.message());
    let r = RangeError::new("out of range");
    println!("{} {}", r.message(), r.dyn_ref::<Error>().is_some());
    let any: JsValue = m.clone().into();
    println!("{} {}", any.dyn_ref::<Map>().is_some(), any.dyn_ref::<Error>().is_some());
    println!("{}", JsDate::utc(2020.0, 0.0, 1.0));
    MAX_SAFE.with(|n| println!("{n}"));
    println!("{:?} {}", decode("a%20b"), decode("%E0%A4%A").is_err());
    let mut buf = [0u8; 16];
    random_fill(&mut buf[4..12]);
    println!("{} {} {}", buf[..4].iter().all(|b| *b == 0), buf[12..].iter().all(|b| *b == 0), buf[4..12].iter().any(|b| *b != 0));
    let bytes = TextEncoder::new().encode("h\u{e9}llo");
    println!("{:?} {:?}", bytes, TextDecoder::new().decode_bytes(&bytes[1..]));
}
