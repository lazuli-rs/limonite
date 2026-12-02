//! @floating-ui/core's index (computePosition, detectOverflow, the middleware) over lazuli-floating-ui, for measuring
//! the port's JS against Floating UI's own.
#![allow(non_snake_case)]
use lazuli_floating_ui::core;
use lazuli_floating_ui::support::R;
use port::web::{thrown_to_js, value_from_js, value_to_js, Js};
use port::Value;
use wasm_bindgen::prelude::*;

fn val(v: &JsValue) -> Value { value_from_js(unsafe { ::core::mem::transmute_copy::<JsValue, Js>(v) }) }
fn js(j: Js) -> JsValue { unsafe { ::core::mem::transmute(j) } }
fn ret(r: R<Value>) -> Result<JsValue, JsValue> { r.map(|v| js(value_to_js(&v))).map_err(|e| js(thrown_to_js(e))) }

#[wasm_bindgen]
pub fn computePosition(reference: JsValue, floating: JsValue, config: JsValue) -> JsValue {
    js(core::computePosition(val(&reference), val(&floating), val(&config)).as_js())
}
#[wasm_bindgen]
pub fn detectOverflow(state: JsValue, options: JsValue) -> JsValue { js(lazuli_floating_ui::support::spawn_promise(core::detectOverflow(val(&state), val(&options))).as_js()) }
#[wasm_bindgen]
pub fn arrow(o: JsValue) -> Result<JsValue, JsValue> { ret(core::arrow(val(&o))) }
#[wasm_bindgen]
pub fn autoPlacement(o: JsValue) -> Result<JsValue, JsValue> { ret(core::autoPlacement(val(&o))) }
#[wasm_bindgen]
pub fn flip(o: JsValue) -> Result<JsValue, JsValue> { ret(core::flip(val(&o))) }
#[wasm_bindgen]
pub fn hide(o: JsValue) -> Result<JsValue, JsValue> { ret(core::hide(val(&o))) }
#[wasm_bindgen]
pub fn inline(o: JsValue) -> Result<JsValue, JsValue> { ret(core::inline(val(&o))) }
#[wasm_bindgen]
pub fn offset(o: JsValue) -> Result<JsValue, JsValue> { ret(core::offset(val(&o))) }
#[wasm_bindgen]
pub fn shift(o: JsValue) -> Result<JsValue, JsValue> { ret(core::shift(val(&o))) }
#[wasm_bindgen]
pub fn limitShift(o: JsValue) -> Result<JsValue, JsValue> { ret(core::limitShift(val(&o))) }
#[wasm_bindgen]
pub fn size(o: JsValue) -> Result<JsValue, JsValue> { ret(core::size(val(&o))) }
