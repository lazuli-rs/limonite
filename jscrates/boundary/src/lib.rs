//! Every boundary type both ways (docs/TORTURE.md T35), used from JS by test.mjs. expected.out is what the same crate
//! prints built for wasm by wasm-bindgen (oracle.sh): the JS build must give the same values, lone surrogates and all.
use wasm_bindgen::prelude::*;

#[wasm_bindgen] pub fn u8_(x: u8) -> u8 { x }
#[wasm_bindgen] pub fn i8_(x: i8) -> i8 { x }
#[wasm_bindgen] pub fn u16_(x: u16) -> u16 { x }
#[wasm_bindgen] pub fn i16_(x: i16) -> i16 { x }
#[wasm_bindgen] pub fn u32_(x: u32) -> u32 { x }
#[wasm_bindgen] pub fn i32_(x: i32) -> i32 { x }
#[wasm_bindgen] pub fn u64_(x: u64) -> u64 { x }
#[wasm_bindgen] pub fn i64_(x: i64) -> i64 { x }
#[wasm_bindgen] pub fn u128_(x: u128) -> u128 { x }
#[wasm_bindgen] pub fn i128_(x: i128) -> i128 { x }
#[wasm_bindgen] pub fn usize_(x: usize) -> usize { x }
#[wasm_bindgen] pub fn isize_(x: isize) -> isize { x }
#[wasm_bindgen] pub fn f32_(x: f32) -> f32 { x }
#[wasm_bindgen] pub fn f64_(x: f64) -> f64 { x }
#[wasm_bindgen] pub fn bool_(x: bool) -> bool { x }
#[wasm_bindgen] pub fn char_(x: char) -> char { x }
/// what Rust sees: its length in bytes, its chars
#[wasm_bindgen] pub fn str_seen(s: &str) -> String { format!("{} {:?}", s.len(), s) }
#[wasm_bindgen] pub fn string_(s: String) -> String { s }
#[wasm_bindgen] pub fn string_out(n: u32) -> String { ["", "é", "😀", "\u{feff}x", "a\0b"][n as usize % 5].to_string() }
#[wasm_bindgen] pub fn opt_string(s: Option<String>) -> Option<String> { s.map(|s| s + "!") }
#[wasm_bindgen] pub fn opt_u32(x: Option<u32>) -> Option<u32> { x.map(|x| x.wrapping_add(1)) }
#[wasm_bindgen] pub fn opt_u64(x: Option<u64>) -> Option<u64> { x }
#[wasm_bindgen] pub fn opt_f64(x: Option<f64>) -> Option<f64> { x }
#[wasm_bindgen] pub fn opt_bool(x: Option<bool>) -> Option<bool> { x.map(|b| !b) }
#[wasm_bindgen] pub fn opt_char(x: Option<char>) -> Option<char> { x }
#[wasm_bindgen] pub fn opt_i8(x: Option<i8>) -> Option<i8> { x }
#[wasm_bindgen] pub fn bytes_seen(b: &[u8]) -> String { format!("{b:?}") }
#[wasm_bindgen] pub fn bytes_mut(b: &mut [u8]) { for x in b.iter_mut() { *x = x.wrapping_mul(2) } }
#[wasm_bindgen] pub fn bytes_out(n: u32) -> Vec<u8> { (0..n).map(|i| (i * 51) as u8).collect() }
#[wasm_bindgen] pub fn f64s(v: Vec<f64>) -> Vec<f64> { v.into_iter().rev().collect() }
#[wasm_bindgen] pub fn i32s(v: &[i32]) -> Box<[i32]> { v.iter().map(|x| x.wrapping_neg()).collect() }
#[wasm_bindgen] pub fn u64s(v: &[u64]) -> Vec<u64> { v.to_vec() }
#[wasm_bindgen] pub fn opt_bytes(v: Option<Vec<u8>>) -> Option<Vec<u8>> { v }
#[wasm_bindgen] pub fn strings(v: Vec<String>) -> Vec<String> { v.into_iter().map(|s| s.to_uppercase()).collect() }
#[wasm_bindgen] pub fn value(v: JsValue) -> JsValue { v }
#[wasm_bindgen] pub fn value_kind(v: &JsValue) -> String { format!("null {} undefined {} string {:?} f64 {:?} bool {:?}", v.is_null(), v.is_undefined(), v.as_string(), v.as_f64(), v.as_bool()) }
#[wasm_bindgen] pub fn checked(x: i32) -> Result<i32, JsError> { x.checked_mul(1000).ok_or_else(|| JsError::new(&format!("{x} * 1000 overflows"))) }
#[wasm_bindgen] pub fn checked_value(x: u32) -> Result<u32, JsValue> { if x == 0 { Err(JsValue::from_str("zero")) } else { Ok(x) } }

#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shade { Light = 1, Dark = 7, Mid }
#[wasm_bindgen] pub fn shade(s: Shade) -> Shade { match s { Shade::Light => Shade::Dark, Shade::Dark => Shade::Mid, Shade::Mid => Shade::Light } }
#[wasm_bindgen] pub fn opt_shade(s: Option<Shade>) -> Option<Shade> { s }

#[wasm_bindgen]
pub struct Pair { pub a: u64, pub b: f32, name: String }
#[wasm_bindgen]
impl Pair {
    #[wasm_bindgen(constructor)] pub fn new(a: u64, b: f32, name: String) -> Pair { Pair { a, b, name } }
    #[wasm_bindgen(getter)] pub fn name(&self) -> String { self.name.clone() }
    #[wasm_bindgen(setter)] pub fn set_name(&mut self, n: String) { self.name = n }
    pub fn swapped(&self) -> Pair { Pair { a: self.b as u64, b: self.a as f32, name: self.name.chars().rev().collect() } }
}
#[wasm_bindgen] pub fn opt_pair(p: Option<Pair>) -> Option<String> { p.map(|p| format!("{} {} {}", p.a, p.b, p.name)) }

// JsString against String (docs/TORTURE.md T38): separate types, converted only where written; the conversion turns
// lone surrogates into U+FFFD, and JsString's `== str` converts inside the comparison
use js_sys::JsString;
#[wasm_bindgen] pub fn js_eq(a: JsString, b: &str) -> bool { a == b }
#[wasm_bindgen] pub fn js_len(a: &JsString) -> String { format!("{} units, {} bytes as String, valid {}", a.length(), String::from(a.clone()).len(), a.is_valid_utf16()) }
#[wasm_bindgen] pub fn js_to_string(a: JsString) -> String { String::from(a) }
#[wasm_bindgen] pub fn js_units(a: &JsString) -> Vec<u16> { a.iter().collect() }
#[wasm_bindgen] pub fn js_from(s: &str) -> JsString { JsString::from(s) }
#[wasm_bindgen] pub fn js_concat(a: &JsString, s: &str) -> JsString { a.concat(&JsValue::from_str(s)) }
/// the same key three ways: a Rust HashMap of Strings, a JS Map, and as_string
#[wasm_bindgen]
pub fn keys(js: JsString) -> String {
    let mut h = std::collections::HashMap::new();
    h.insert(String::from("é"), 1);
    h.insert(String::from("\u{fffd}"), 2);
    let m = js_sys::Map::new();
    m.set(&JsValue::from_str("é"), &JsValue::from(1));
    m.set(&JsValue::from_str("\u{fffd}"), &JsValue::from(2));
    format!("hash {:?} map {:?} as_string {:?} eq_str {}", h.get(&String::from(js.clone())), m.get(&js).as_f64(), js.as_string(), js == "é")
}
