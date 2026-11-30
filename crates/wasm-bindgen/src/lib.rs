//! limonite drop-in for `wasm-bindgen` 0.2. A `JsValue` holds the JS value itself (no table of handles), so crossing
//! to JS costs nothing. Covered so far: `JsValue` and its conversions and checks, `JsCast`, `#[wasm_bindgen]` on
//! exported items, and `#[wasm_bindgen] extern` blocks of JS imports (see the macro). See crates/README.md.
// (an extern block here is a JS template, typed by each declaration: `str`, `String` and one template declared with two
// signatures are what it means, not FFI mistakes)
#![allow(improper_ctypes, clashing_extern_declarations)]
#![allow(clippy::new_without_default)]
use core::fmt;

pub use limonite_wb_macro::wasm_bindgen;

/// Any JS value, including `null` and `undefined`. Cloning it copies the reference, as in JS.
#[repr(transparent)]
pub struct JsValue(*mut ());

unsafe extern "C" {
    #[link_name = "js:= $0"]
    fn js_num(x: f64) -> JsValue;
    #[link_name = "js:= $0"]
    fn js_bool(x: bool) -> JsValue;
    #[link_name = "js:= $0"]
    fn js_str(x: &str) -> JsValue;
    #[link_name = "js:= undefined"]
    fn js_undefined() -> JsValue;
    #[link_name = "js:= typeof $0 === \"number\""]
    fn is_num(v: &JsValue) -> bool;
    #[link_name = "js:= $0"]
    fn as_num(v: &JsValue) -> f64;
    #[link_name = "js:= typeof $0 === \"boolean\""]
    fn is_bool(v: &JsValue) -> bool;
    #[link_name = "js:= $0"]
    fn as_bool_(v: &JsValue) -> bool;
    #[link_name = "js:= typeof $0 === \"string\""]
    fn is_str(v: &JsValue) -> bool;
    #[link_name = "js:= String($0)"]
    fn to_str(v: &JsValue) -> String;
    #[link_name = "js:= $0 === null"]
    fn is_null_(v: &JsValue) -> bool;
    #[link_name = "js:= $0 === undefined"]
    fn is_undefined_(v: &JsValue) -> bool;
    #[link_name = "js:= typeof $0 === \"object\" && $0 !== null"]
    fn is_object_(v: &JsValue) -> bool;
    #[link_name = "js:= typeof $0 === \"function\""]
    fn is_function_(v: &JsValue) -> bool;
    #[link_name = "js:= !!$0"]
    fn is_truthy_(v: &JsValue) -> bool;
    #[link_name = "js:= $0 === $1"]
    fn same(a: &JsValue, b: &JsValue) -> bool;
}

impl JsValue {
    pub const NULL: JsValue = JsValue(core::ptr::null_mut());
    pub fn undefined() -> JsValue { unsafe { js_undefined() } }
    pub fn null() -> JsValue { JsValue::NULL }
    pub fn from_f64(n: f64) -> JsValue { unsafe { js_num(n) } }
    pub fn from_bool(b: bool) -> JsValue { unsafe { js_bool(b) } }
    pub fn from_str(s: &str) -> JsValue { unsafe { js_str(s) } }
    pub fn as_f64(&self) -> Option<f64> { if unsafe { is_num(self) } { Some(unsafe { as_num(self) }) } else { None } }
    pub fn as_bool(&self) -> Option<bool> { if unsafe { is_bool(self) } { Some(unsafe { as_bool_(self) }) } else { None } }
    pub fn as_string(&self) -> Option<String> { if unsafe { is_str(self) } { Some(unsafe { to_str(self) }) } else { None } }
    pub fn is_null(&self) -> bool { unsafe { is_null_(self) } }
    pub fn is_undefined(&self) -> bool { unsafe { is_undefined_(self) } }
    pub fn is_null_or_undefined(&self) -> bool { self.is_null() || self.is_undefined() }
    pub fn is_string(&self) -> bool { unsafe { is_str(self) } }
    pub fn is_object(&self) -> bool { unsafe { is_object_(self) } }
    pub fn is_function(&self) -> bool { unsafe { is_function_(self) } }
    pub fn is_truthy(&self) -> bool { unsafe { is_truthy_(self) } }
    pub fn is_falsy(&self) -> bool { !self.is_truthy() }
}

impl Clone for JsValue { fn clone(&self) -> JsValue { JsValue(self.0) } }
impl PartialEq for JsValue { fn eq(&self, o: &JsValue) -> bool { unsafe { same(self, o) } } }
impl fmt::Debug for JsValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "JsValue({})", unsafe { to_str(self) }) }
}
impl Eq for JsValue {}
impl Default for JsValue { fn default() -> JsValue { JsValue::undefined() } }
impl AsRef<JsValue> for JsValue { fn as_ref(&self) -> &JsValue { self } }

impl From<f64> for JsValue { fn from(n: f64) -> JsValue { JsValue::from_f64(n) } }
impl From<f32> for JsValue { fn from(n: f32) -> JsValue { JsValue::from_f64(n as f64) } }
impl From<i32> for JsValue { fn from(n: i32) -> JsValue { JsValue::from_f64(n as f64) } }
impl From<u32> for JsValue { fn from(n: u32) -> JsValue { JsValue::from_f64(n as f64) } }
impl From<bool> for JsValue { fn from(b: bool) -> JsValue { JsValue::from_bool(b) } }
impl From<&str> for JsValue { fn from(s: &str) -> JsValue { JsValue::from_str(s) } }
impl From<String> for JsValue { fn from(s: String) -> JsValue { JsValue::from_str(&s) } }
impl From<&String> for JsValue { fn from(s: &String) -> JsValue { JsValue::from_str(s) } }

/// Casts between JS types. Types are newtypes over `JsValue` (`#[repr(transparent)]`), so a cast is free.
pub trait JsCast where Self: AsRef<JsValue> + Into<JsValue> {
    fn instanceof(val: &JsValue) -> bool;
    fn is_type_of(val: &JsValue) -> bool { Self::instanceof(val) }
    fn unchecked_from_js(val: JsValue) -> Self;
    fn unchecked_from_js_ref(val: &JsValue) -> &Self;
    fn has_type<T: JsCast>(&self) -> bool { T::is_type_of(self.as_ref()) }
    fn dyn_into<T: JsCast>(self) -> Result<T, Self> { if self.has_type::<T>() { Ok(self.unchecked_into()) } else { Err(self) } }
    fn dyn_ref<T: JsCast>(&self) -> Option<&T> { if self.has_type::<T>() { Some(self.unchecked_ref()) } else { None } }
    fn unchecked_into<T: JsCast>(self) -> T { T::unchecked_from_js(self.into()) }
    fn unchecked_ref<T: JsCast>(&self) -> &T { T::unchecked_from_js_ref(self.as_ref()) }
    fn is_instance_of<T: JsCast>(&self) -> bool { T::instanceof(self.as_ref()) }
}
impl JsCast for JsValue {
    fn instanceof(_: &JsValue) -> bool { true }
    fn unchecked_from_js(val: JsValue) -> JsValue { val }
    fn unchecked_from_js_ref(val: &JsValue) -> &JsValue { val }
}

/// A value given to JS by value from a `#[wasm_bindgen] extern` function: imported types and string enums.
pub trait JsArg { #[doc(hidden)] fn __limonite_to_js(self) -> JsValue; }
/// A value an extern function gets back from JS.
pub trait JsReturn: Sized { #[doc(hidden)] fn __limonite_from_js(v: JsValue) -> Self; }
impl JsArg for JsValue { fn __limonite_to_js(self) -> JsValue { self } }
impl JsReturn for JsValue { fn __limonite_from_js(v: JsValue) -> JsValue { v } }

/// Bytes JS sees as a `Uint8ClampedArray` (canvas `ImageData`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Clamped<T>(pub T);
impl<T> core::ops::Deref for Clamped<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
impl<T> core::ops::DerefMut for Clamped<T> { fn deref_mut(&mut self) -> &mut T { &mut self.0 } }
unsafe extern "C" {
    #[link_name = "js:= new Uint8ClampedArray($0.buffer, $0.byteOffset, $0.length)"]
    fn clamped_view(b: &[u8]) -> JsValue;
    #[link_name = "js:= $0"]
    fn bytes_of(v: JsValue) -> Vec<u8>;
}
impl JsArg for Clamped<&[u8]> { fn __limonite_to_js(self) -> JsValue { unsafe { clamped_view(self.0) } } }
impl JsArg for Clamped<&mut [u8]> { fn __limonite_to_js(self) -> JsValue { unsafe { clamped_view(self.0) } } }
impl JsArg for Clamped<Vec<u8>> { fn __limonite_to_js(self) -> JsValue { unsafe { clamped_view(&self.0) } } }
impl JsReturn for Clamped<Vec<u8>> { fn __limonite_from_js(v: JsValue) -> Clamped<Vec<u8>> { Clamped(unsafe { bytes_of(v) }) } }

/// An imported JS global, declared in a `#[wasm_bindgen] extern` block as a `static` (`window`, `document`): read
/// each time `with` is called.
pub struct JsThreadLocal<T: 'static> { #[doc(hidden)] pub __init: fn() -> T }
impl<T> JsThreadLocal<T> {
    pub fn with<F: FnOnce(&T) -> R, R>(&'static self, f: F) -> R { f(&(self.__init)()) }
}

// ---- closures: a Rust closure as a JS function

#[unsafe(link_section = "js:closure0")]
fn closure0<R, F: FnMut() -> R + 'static>(_f: F) -> JsValue { unreachable!() }
#[unsafe(link_section = "js:closure1")]
fn closure1<A, R, F: FnMut(A) -> R + 'static>(_f: F) -> JsValue { unreachable!() }

/// A Rust closure that JS can call (`Closure<dyn FnMut()>`, `Closure<dyn FnMut(Event)>`). The JS function is an
/// ordinary function the garbage collector owns, so `forget` and dropping both just let go of the Rust handle.
pub struct Closure<T: ?Sized> { js: JsValue, _t: core::marker::PhantomData<Box<T>> }

/// The closure types JS can call: `dyn FnMut(..)`/`dyn Fn(..)` with no argument or one.
pub trait WasmClosure { #[doc(hidden)] fn __limonite_function(b: Box<Self>) -> JsValue; }
impl<R: 'static> WasmClosure for dyn FnMut() -> R { fn __limonite_function(mut b: Box<Self>) -> JsValue { closure0(move || b()) } }
impl<R: 'static> WasmClosure for dyn Fn() -> R { fn __limonite_function(b: Box<Self>) -> JsValue { closure0(move || b()) } }
impl<A: 'static, R: 'static> WasmClosure for dyn FnMut(A) -> R { fn __limonite_function(mut b: Box<Self>) -> JsValue { closure1(move |a: A| b(a)) } }
impl<A: 'static, R: 'static> WasmClosure for dyn Fn(A) -> R { fn __limonite_function(b: Box<Self>) -> JsValue { closure1(move |a: A| b(a)) } }

/// A closure that can become a `Closure<T>`.
pub trait IntoWasmClosure<T: ?Sized> { #[doc(hidden)] fn __limonite_unsize(self: Box<Self>) -> Box<T>; }
impl<R: 'static, F: FnMut() -> R + 'static> IntoWasmClosure<dyn FnMut() -> R> for F { fn __limonite_unsize(self: Box<Self>) -> Box<dyn FnMut() -> R> { self } }
impl<R: 'static, F: Fn() -> R + 'static> IntoWasmClosure<dyn Fn() -> R> for F { fn __limonite_unsize(self: Box<Self>) -> Box<dyn Fn() -> R> { self } }
impl<A: 'static, R: 'static, F: FnMut(A) -> R + 'static> IntoWasmClosure<dyn FnMut(A) -> R> for F { fn __limonite_unsize(self: Box<Self>) -> Box<dyn FnMut(A) -> R> { self } }
impl<A: 'static, R: 'static, F: Fn(A) -> R + 'static> IntoWasmClosure<dyn Fn(A) -> R> for F { fn __limonite_unsize(self: Box<Self>) -> Box<dyn Fn(A) -> R> { self } }

impl<T: ?Sized + WasmClosure> Closure<T> {
    pub fn new<F: IntoWasmClosure<T> + 'static>(f: F) -> Closure<T> { Closure::wrap(Box::new(f).__limonite_unsize()) }
    pub fn wrap(b: Box<T>) -> Closure<T> { Closure { js: T::__limonite_function(b), _t: core::marker::PhantomData } }
    /// Lets the JS side keep the function; here it always does.
    pub fn forget(self) {}
    pub fn into_js_value(self) -> JsValue { self.js }
}
impl Closure<dyn FnMut()> {
    /// A closure JS calls once (later calls do nothing).
    pub fn once<F: FnOnce() + 'static>(f: F) -> Closure<dyn FnMut()> { let mut f = Some(f); Closure::wrap(Box::new(move || if let Some(f) = f.take() { f() })) }
    pub fn once_into_js<F: FnOnce() + 'static>(f: F) -> JsValue { Closure::once(f).into_js_value() }
}
impl<T: ?Sized> AsRef<JsValue> for Closure<T> { fn as_ref(&self) -> &JsValue { &self.js } }
impl<T: ?Sized> fmt::Debug for Closure<T> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("Closure { .. }") } }

pub mod closure { pub use crate::{Closure, IntoWasmClosure, WasmClosure}; }

/// A JS `Error` with a message: what an exported function returning `Result<T, JsError>` throws for `Err`. Any Rust
/// error converts to one (its `Display` is the message), so `?` works in such a function.
pub struct JsError { value: JsValue }
unsafe extern "C" {
    #[link_name = "js:= new Error($0)"]
    fn js_error(msg: &str) -> JsValue;
}
impl JsError { pub fn new(s: &str) -> JsError { JsError { value: unsafe { js_error(s) } } } }
impl<E: std::error::Error> From<E> for JsError { fn from(e: E) -> JsError { JsError::new(&e.to_string()) } }
impl From<JsError> for JsValue { fn from(e: JsError) -> JsValue { e.value } }
impl fmt::Debug for JsError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "JsError({:?})", self.value) } }

/// Throws a JS value as an exception, from Rust code that JS called. Nothing after it runs, and destructors of the
/// frames it leaves do not run either, as with a panic under panic = "abort".
pub fn throw_val(v: JsValue) -> ! {
    unsafe extern "C" { #[link_name = "js:= (() => { throw $0; })()"] fn throw(v: JsValue); }
    unsafe { throw(v) };
    unreachable!()
}
/// Throws a JS `Error` with this message
pub fn throw_str(s: &str) -> ! { throw_val(JsError::new(s).into()) }

#[doc(hidden)]
#[path = "rt.rs"]
pub mod __rt;

pub mod prelude {
    pub use crate::{wasm_bindgen, Clamped, Closure, JsCast, JsError, JsValue};
}
