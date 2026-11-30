//! Panics and JS exceptions crossing Rust frames (docs/TORTURE.md T33, T34), used from JS by test.mjs.
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! { static LOG: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) }; }

#[wasm_bindgen] pub fn len() -> u32 { LOG.with(|l| l.borrow().len() as u32) }
/// pushes x, and panics on 13 while the RefMut is live (T33)
#[wasm_bindgen] pub fn push(x: u32) { LOG.with(|l| { let mut v = l.borrow_mut(); v.push(x); if x == 13 { panic!("13 while borrowed, {} in the log", v.len()) } }) }

// three Rust frames between JS and the callback, the log borrowed in the middle one (T34)
fn one(f: &js_sys::Function) -> u32 { two(f) + 1 }
fn two(f: &js_sys::Function) -> u32 { LOG.with(|l| { let mut v = l.borrow_mut(); v.push(99); three(f) }) }
fn three(f: &js_sys::Function) -> u32 { unsafe { call_it(f) } }
unsafe extern "C" {
    /// infallible: a throw goes through the Rust frames
    #[link_name = "js:= $0()"] fn call_it(f: &js_sys::Function) -> u32;
}
#[wasm_bindgen] pub fn through(f: &js_sys::Function) -> u32 { one(f) }

// the same with a fallible import (js_sys's call0, `catch`): the exception is an Err, passed up with `?`
fn one_c(f: &js_sys::Function) -> Result<u32, JsValue> { Ok(two_c(f)? + 1) }
fn two_c(f: &js_sys::Function) -> Result<u32, JsValue> { LOG.with(|l| { l.borrow_mut().push(98); three_c(f) }) }
fn three_c(f: &js_sys::Function) -> Result<u32, JsValue> { Ok(f.call0(&JsValue::NULL)?.as_f64().unwrap_or(-1.0) as u32) }
#[wasm_bindgen] pub fn through_caught(f: &js_sys::Function) -> Result<u32, JsValue> { one_c(f) }
