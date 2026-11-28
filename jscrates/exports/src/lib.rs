//! A library for JS: functions, classes, errors, async and a panic, used from plain JS by test.mjs.
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

// a dependency's exports, re-exported: these reach JS, its other exports do not
pub use reactive::extra::*;
pub use reactive::{version, Counter};

#[wasm_bindgen(start)]
fn start() { println!("module loaded"); }

#[wasm_bindgen]
pub fn add(a: i32, b: i32) -> i32 { a.wrapping_add(b) }

#[wasm_bindgen(js_name = greet)]
pub fn greeting(name: &str) -> String { format!("hello, {name}") }

/// an Err is thrown
#[wasm_bindgen]
pub fn parse_number(s: &str) -> Result<f64, JsError> { Ok(s.trim().parse::<f64>()?) }

#[wasm_bindgen]
pub fn double(x: u64) -> u64 { x.wrapping_mul(2) }

#[wasm_bindgen]
pub fn sum(xs: &[f64]) -> f64 { xs.iter().sum() }

#[wasm_bindgen]
pub fn describe(x: Option<u32>) -> Option<String> { x.map(|x| format!("<{x}>")) }

#[wasm_bindgen]
pub fn bytes(n: u8) -> Vec<u8> { (0..n).collect() }

/// A signal, Solid-shaped: a value and the JS functions to call when it changes
struct Inner { value: JsValue, observers: Vec<js_sys::Function> }

#[wasm_bindgen]
pub struct Signal { inner: Rc<RefCell<Inner>> }

#[wasm_bindgen]
impl Signal {
    #[wasm_bindgen(constructor)]
    pub fn new(initial: JsValue) -> Signal { Signal { inner: Rc::new(RefCell::new(Inner { value: initial, observers: vec![] })) } }
    pub fn get(&self) -> JsValue { self.inner.borrow().value.clone() }
    /// calls each observer with the new value; an observer may read the signal
    pub fn set(&self, v: JsValue) -> Result<(), JsValue> {
        self.inner.borrow_mut().value = v.clone();
        let observers = self.inner.borrow().observers.clone();
        for f in observers { f.call1(&JsValue::undefined(), &v)?; }
        Ok(())
    }
    pub fn subscribe(&self, f: js_sys::Function) { self.inner.borrow_mut().observers.push(f) }
    #[wasm_bindgen(getter)]
    pub fn observers(&self) -> u32 { self.inner.borrow().observers.len() as u32 }
}

#[wasm_bindgen(js_name = createSignal)]
pub fn create_signal(initial: JsValue) -> Signal { Signal::new(initial) }

#[wasm_bindgen]
pub struct Point {
    pub x: f64,
    pub y: f64,
    #[wasm_bindgen(readonly)]
    pub id: u32,
    label: String,
}

#[wasm_bindgen]
impl Point {
    #[wasm_bindgen(constructor)]
    pub fn new(x: f64, y: f64) -> Point { Point { x, y, id: 7, label: "p".into() } }
    pub fn origin() -> Point { Point { x: 0.0, y: 0.0, id: 0, label: "origin".into() } }
    pub fn length(&self) -> f64 { (self.x * self.x + self.y * self.y).sqrt() }
    pub fn scale(&mut self, k: f64) { self.x *= k; self.y *= k; }
    pub fn plus(&self, other: &Point) -> Point { Point { x: self.x + other.x, y: self.y + other.y, id: self.id, label: self.label.clone() } }
    /// takes the point: the JS object is unusable afterwards
    pub fn into_coords(self) -> Vec<f64> { vec![self.x, self.y] }
    #[wasm_bindgen(getter)]
    pub fn label(&self) -> String { self.label.clone() }
    #[wasm_bindgen(setter)]
    pub fn set_label(&mut self, l: String) { self.label = l }
}

#[wasm_bindgen]
pub async fn later(x: u32) -> u32 { x + 1 }

#[wasm_bindgen]
pub async fn later_err(fail: bool) -> Result<u32, JsError> { if fail { Err(JsError::new("later failed")) } else { Ok(1) } }

#[wasm_bindgen]
pub fn boom(n: u32) -> u32 { let v = vec![1u32]; v[n as usize] }

#[wasm_bindgen]
#[derive(Clone, Copy, Debug)]
pub enum Color { Red, Green = 5, Blue }

#[wasm_bindgen]
pub fn next_color(c: Color) -> Color { match c { Color::Red => Color::Green, Color::Green => Color::Blue, Color::Blue => Color::Red } }

/// its drop prints, so JS gets `[Symbol.dispose]()` (Point has none: dropping it does nothing a program can see)
#[wasm_bindgen]
pub struct Guard { name: String }
impl Drop for Guard { fn drop(&mut self) { println!("dropped {}", self.name) } }
#[wasm_bindgen]
impl Guard {
    #[wasm_bindgen(constructor)]
    pub fn new(name: String) -> Guard { Guard { name } }
}

/// a class defined in JS, exported as a constant (limonite's `constant`)
#[wasm_bindgen(js_name = AppError, constant)]
pub fn app_error_class() -> JsValue {
    unsafe extern "C" { #[link_name = "js:= class AppError extends Error { constructor(m) { super(m); this.name = \"AppError\"; } }"] fn class() -> JsValue; }
    unsafe { class() }
}
