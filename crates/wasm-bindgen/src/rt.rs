#![allow(improper_ctypes, clashing_extern_declarations)]
//! What the functions `#[wasm_bindgen]` writes for exports call (compiler/src/exports.rs has the JS side).
//!
//! An exported function's Rust wrapper takes and returns `JsValue`s. It converts each argument with `FromJs` (or
//! `RefFromJs`/`RefMutFromJs` for references), checking its type: JS callers are not type-checked, so a wrong argument
//! is a `TypeError` naming the function and the parameter, not a wrong result. The result goes back with `ReturnJs`,
//! where an `Err` becomes a JS exception. These errors are thrown only after the Rust code has returned, so every
//! destructor (a `RefCell` borrow, say) has run; a panic instead poisons the module (runtime/rt.js, `$call`).
//!
//! An exported struct lives in its JS object as a pointer to a `Slot`: a `RefCell<Option<T>>`, `None` once a method
//! taking `self` has moved the value out. `&self` methods borrow it, `&mut self` methods borrow it mutably, so a
//! re-entrant call that would alias a `&mut` is a `TypeError` too, as in wasm-bindgen.
use crate::{JsCast, JsValue};
use core::cell::{Ref, RefCell, RefMut};
use core::ops::{Deref, DerefMut};

unsafe extern "C" {
    #[link_name = "js:= $argError($0, $1, $2, $3, $4)"]
    fn arg_error(at: &str, param: &str, kind: u32, what: &str, v: &JsValue) -> JsValue;
    #[link_name = "js:= $throwOwn($0)"]
    fn throw(v: JsValue);
    #[link_name = "js:= $wrap($0, $1)"]
    fn make_wrapper(class: &str, raw: JsValue) -> JsValue;
    #[link_name = "js:= $unwrap($0, $1)"]
    fn raw_of(class: &str, v: &JsValue) -> JsValue;
    #[link_name = "js:= typeof $0 === \"number\" && Number.isInteger($0) && $0 >= $1 && $0 <= $2"]
    fn is_int(v: &JsValue, min: f64, max: f64) -> bool;
    #[link_name = "js:= typeof $0 === \"bigint\" && BigInt.asUintN(64, $0) === $0"]
    fn is_u64(v: &JsValue) -> bool;
    #[link_name = "js:= typeof $0 === \"bigint\" && BigInt.asIntN(64, $0) === $0"]
    fn is_i64(v: &JsValue) -> bool;
    #[link_name = "js:= typeof $0 === \"bigint\" && BigInt.asUintN(128, $0) === $0"]
    fn is_u128(v: &JsValue) -> bool;
    #[link_name = "js:= typeof $0 === \"bigint\" && BigInt.asIntN(128, $0) === $0"]
    fn is_i128(v: &JsValue) -> bool;
    #[link_name = "js:= $0"]
    fn u64_of(v: &JsValue) -> u64;
    #[link_name = "js:= $0"]
    fn i64_of(v: &JsValue) -> i64;
    #[link_name = "js:= $0"]
    fn u128_of(v: &JsValue) -> u128;
    #[link_name = "js:= $0"]
    fn i128_of(v: &JsValue) -> i128;
    #[link_name = "js:= $0"]
    fn u64_js(v: u64) -> JsValue;
    #[link_name = "js:= $0"]
    fn i64_js(v: i64) -> JsValue;
    #[link_name = "js:= $0"]
    fn u128_js(v: u128) -> JsValue;
    #[link_name = "js:= $0"]
    fn i128_js(v: i128) -> JsValue;
    #[link_name = "js:= String.fromCodePoint($0)"]
    fn char_js(c: u32) -> JsValue;
    #[link_name = "js:= typeof $0 === \"string\" && $0.length > 0 && $0.length <= 2 && [...$0].length === 1 ? $0.codePointAt(0) : -1"]
    fn char_of(v: &JsValue) -> f64;
    #[link_name = "js:= Array.isArray($0)"]
    fn is_array(v: &JsValue) -> bool;
    #[link_name = "js:= $0"]
    fn values_of(v: &JsValue) -> Vec<JsValue>;
    #[link_name = "js:= $0"]
    fn values_js(v: &[JsValue]) -> JsValue;
}

/// Why a JS argument was refused. The message is put together by the runtime (`$argError`), from static strings, so
/// exports do not bring Rust's formatting machinery along.
#[derive(Clone, Copy, Debug)]
pub struct ArgErr { kind: u32, what: &'static str }
impl ArgErr {
    /// not the expected type: `what` is that type ("number", "integer that fits u8", "Point", or a Rust type name,
    /// whose paths the runtime leaves out)
    pub const fn expected(what: &'static str) -> ArgErr { ArgErr { kind: 0, what } }
    /// an exported object already borrowed by a `&mut self` method still running
    pub const fn busy(class: &'static str) -> ArgErr { ArgErr { kind: 1, what: class } }
    /// an exported object whose value was moved out (a method taking `self`, `[Symbol.dispose]`)
    pub const fn moved(class: &'static str) -> ArgErr { ArgErr { kind: 2, what: class } }
    fn raise(self, at: &'static str, param: &'static str, v: &JsValue) -> JsValue { unsafe { arg_error(at, param, self.kind, self.what, v) } }
}

/// Ok: the value for JS; Err: thrown as a JS exception (after everything in the wrapper has been dropped)
pub fn finish(r: Result<JsValue, JsValue>) -> JsValue {
    match r {
        Ok(v) => v,
        Err(e) => { unsafe { throw(e) }; unreachable!() }
    }
}

/// `limonite build --trust-boundary` (for callers type-checked against the .d.ts): arguments of plain types are not
/// checked. An exported object still is (its class, whether it was moved), as using a wrong one would be memory
/// corruption rather than a wrong value.
#[allow(unexpected_cfgs)]
const CHECK: bool = !cfg!(limonite_trust_boundary);

// ---- JS values to Rust, checked

/// A Rust value made from a JS argument
pub trait FromJs: Sized { fn from_js(v: JsValue) -> Result<Self, ArgErr>; }
/// `&T` from a JS argument: something that keeps the value (a copy, or a borrow of an exported object) while the
/// function runs
pub trait RefFromJs { type Anchor: Deref<Target = Self>; fn ref_from_js(v: &JsValue) -> Result<Self::Anchor, ArgErr>; }
/// `&mut T` from a JS argument
pub trait RefMutFromJs { type Anchor: DerefMut<Target = Self>; fn ref_mut_from_js(v: &JsValue) -> Result<Self::Anchor, ArgErr>; }

pub fn arg<T: FromJs>(v: JsValue, at: &'static str, param: &'static str) -> Result<T, JsValue> { let c = v.clone(); T::from_js(v).map_err(|e| e.raise(at, param, &c)) }
pub fn arg_ref<T: RefFromJs + ?Sized>(v: &JsValue, at: &'static str, param: &'static str) -> Result<T::Anchor, JsValue> { T::ref_from_js(v).map_err(|e| e.raise(at, param, v)) }
pub fn arg_mut<T: RefMutFromJs + ?Sized>(v: &JsValue, at: &'static str, param: &'static str) -> Result<T::Anchor, JsValue> { T::ref_mut_from_js(v).map_err(|e| e.raise(at, param, v)) }

/// A value owned for the length of a call, seen as a reference
pub struct Owned<T>(pub T);
impl<T> Deref for Owned<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
impl<T> DerefMut for Owned<T> { fn deref_mut(&mut self) -> &mut T { &mut self.0 } }

// JS types (JsValue itself, js-sys and web-sys types, imported types): checked with instanceof
impl<T: JsCast> FromJs for T {
    fn from_js(v: JsValue) -> Result<T, ArgErr> { if !CHECK || T::is_type_of(&v) { Ok(T::unchecked_from_js(v)) } else { Err(ArgErr::expected(core::any::type_name::<T>())) } }
}
impl<T: JsCast> RefFromJs for T { type Anchor = Owned<T>; fn ref_from_js(v: &JsValue) -> Result<Owned<T>, ArgErr> { T::from_js(v.clone()).map(Owned) } }

impl FromJs for bool { fn from_js(v: JsValue) -> Result<bool, ArgErr> { if !CHECK { return Ok(unsafe { crate::as_bool_(&v) }) } v.as_bool().ok_or_else(|| ArgErr::expected("boolean")) } }
impl FromJs for f64 { fn from_js(v: JsValue) -> Result<f64, ArgErr> { if !CHECK { return Ok(unsafe { crate::as_num(&v) }) } v.as_f64().ok_or_else(|| ArgErr::expected("number")) } }
impl FromJs for f32 { fn from_js(v: JsValue) -> Result<f32, ArgErr> { if !CHECK { return Ok(unsafe { crate::as_num(&v) } as f32) } v.as_f64().map(|x| x as f32).ok_or_else(|| ArgErr::expected("number")) } }
macro_rules! ints { ($($t:ty)*) => { $(
    impl FromJs for $t {
        fn from_js(v: JsValue) -> Result<$t, ArgErr> {
            if !CHECK { return Ok(unsafe { crate::as_num(&v) } as $t) }
            if unsafe { is_int(&v, <$t>::MIN as f64, <$t>::MAX as f64) } { Ok(v.as_f64().unwrap() as $t) }
            else { Err(ArgErr::expected(concat!("integer that fits ", stringify!($t)))) }
        }
    }
)* } }
ints!(u8 i8 u16 i16 u32 i32 usize isize);
macro_rules! bigs { ($($t:ty, $is:ident, $of:ident;)*) => { $(
    impl FromJs for $t {
        fn from_js(v: JsValue) -> Result<$t, ArgErr> { if !CHECK || unsafe { $is(&v) } { Ok(unsafe { $of(&v) }) } else { Err(ArgErr::expected(concat!("BigInt that fits ", stringify!($t)))) } }
    }
)* } }
bigs!(u64, is_u64, u64_of; i64, is_i64, i64_of; u128, is_u128, u128_of; i128, is_i128, i128_of;);
impl FromJs for char {
    fn from_js(v: JsValue) -> Result<char, ArgErr> { let c = unsafe { char_of(&v) }; if c < 0.0 { Err(ArgErr::expected("string of one character")) } else { char::from_u32(c as u32).ok_or_else(|| ArgErr::expected("string of one character")) } }
}
impl FromJs for String { fn from_js(v: JsValue) -> Result<String, ArgErr> { if !CHECK { return Ok(unsafe { crate::to_str(&v) }) } v.as_string().ok_or_else(|| ArgErr::expected("string")) } }
impl RefFromJs for str { type Anchor = String; fn ref_from_js(v: &JsValue) -> Result<String, ArgErr> { String::from_js(v.clone()) } }
impl RefFromJs for String { type Anchor = Owned<String>; fn ref_from_js(v: &JsValue) -> Result<Owned<String>, ArgErr> { String::from_js(v.clone()).map(Owned) } }
/// null and undefined are None
impl<T: FromJs> FromJs for Option<T> {
    fn from_js(v: JsValue) -> Result<Option<T>, ArgErr> { if v.is_null_or_undefined() { Ok(None) } else { T::from_js(v).map(Some) } }
}
impl FromJs for Vec<JsValue> {
    fn from_js(v: JsValue) -> Result<Vec<JsValue>, ArgErr> { if !CHECK || unsafe { is_array(&v) } { Ok(unsafe { values_of(&v) }) } else { Err(ArgErr::expected("array")) } }
}
/// strings, as a JS array of them
impl FromJs for Vec<String> {
    fn from_js(v: JsValue) -> Result<Vec<String>, ArgErr> {
        let vs = Vec::<JsValue>::from_js(v).map_err(|_| ArgErr::expected("array of strings"))?;
        vs.into_iter().map(|x| String::from_js(x).map_err(|_| ArgErr::expected("array of strings"))).collect()
    }
}
impl IntoJs for Vec<String> { fn into_js(self) -> JsValue { self.into_iter().map(|s| JsValue::from_str(&s)).collect::<Vec<_>>().into_js() } }
/// `&mut [T]` from a typed array: a copy, written back into it when the call ends, as wasm-bindgen does
pub struct Back<T: WriteBack>(Vec<T>, JsValue);
pub trait WriteBack: Sized { fn write_back(js: &JsValue, v: &[Self]); }
impl<T: WriteBack> Deref for Back<T> { type Target = [T]; fn deref(&self) -> &[T] { &self.0 } }
impl<T: WriteBack> DerefMut for Back<T> { fn deref_mut(&mut self) -> &mut [T] { &mut self.0 } }
impl<T: WriteBack> Drop for Back<T> { fn drop(&mut self) { T::write_back(&self.1, &self.0) } }
unsafe extern "C" { #[link_name = "js:= $0.set($1)"] fn set_all(js: &JsValue, from: JsValue); }
// numbers as the typed array of their type, copied in
macro_rules! arrays { ($($t:ty, $js:literal, $is:ident, $of:ident, $to:ident;)*) => { $(
    unsafe extern "C" {
        #[link_name = concat!("js:= $0 instanceof ", $js)] fn $is(v: &JsValue) -> bool;
        #[link_name = "js:= $0"] fn $of(v: &JsValue) -> Vec<$t>;
        #[link_name = "js:= $0.slice()"] fn $to(v: &[$t]) -> JsValue;
    }
    impl WriteBack for $t { fn write_back(js: &JsValue, v: &[$t]) { unsafe { set_all(js, $to(v)) } } }
    impl RefMutFromJs for [$t] { type Anchor = Back<$t>; fn ref_mut_from_js(v: &JsValue) -> Result<Back<$t>, ArgErr> { Vec::<$t>::from_js(v.clone()).map(|x| Back(x, v.clone())) } }
    impl FromJs for Vec<$t> { fn from_js(v: JsValue) -> Result<Vec<$t>, ArgErr> { if !CHECK || unsafe { $is(&v) } { Ok(unsafe { $of(&v) }) } else { Err(ArgErr::expected($js)) } } }
    impl RefFromJs for [$t] { type Anchor = Vec<$t>; fn ref_from_js(v: &JsValue) -> Result<Vec<$t>, ArgErr> { Vec::<$t>::from_js(v.clone()) } }
    impl IntoJs for Vec<$t> { fn into_js(self) -> JsValue { unsafe { $to(&self) } } }
    impl IntoJs for &[$t] { fn into_js(self) -> JsValue { unsafe { $to(self) } } }
    impl FromJs for Box<[$t]> { fn from_js(v: JsValue) -> Result<Box<[$t]>, ArgErr> { Vec::<$t>::from_js(v).map(Vec::into_boxed_slice) } }
    impl IntoJs for Box<[$t]> { fn into_js(self) -> JsValue { unsafe { $to(&self) } } }
)* } }
arrays!(u8, "Uint8Array", is_u8s, u8s_of, u8s_js; i8, "Int8Array", is_i8s, i8s_of, i8s_js; u16, "Uint16Array", is_u16s, u16s_of, u16s_js; i16, "Int16Array", is_i16s, i16s_of, i16s_js;
    u32, "Uint32Array", is_u32s, u32s_of, u32s_js; i32, "Int32Array", is_i32s, i32s_of, i32s_js; f32, "Float32Array", is_f32s, f32s_of, f32s_js; f64, "Float64Array", is_f64s, f64s_of, f64s_js;
    u64, "BigUint64Array", is_u64s, u64s_of, u64s_js; i64, "BigInt64Array", is_i64s, i64s_of, i64s_js;);

// ---- Rust values to JS

/// A Rust value given to JS
pub trait IntoJs { fn into_js(self) -> JsValue; }
impl<T: JsCast> IntoJs for T { fn into_js(self) -> JsValue { self.into() } }
impl IntoJs for () { fn into_js(self) -> JsValue { JsValue::undefined() } }
impl IntoJs for bool { fn into_js(self) -> JsValue { JsValue::from_bool(self) } }
macro_rules! nums { ($($t:ty)*) => { $( impl IntoJs for $t { fn into_js(self) -> JsValue { JsValue::from_f64(self as f64) } } )* } }
nums!(u8 i8 u16 i16 u32 i32 usize isize f32 f64);
impl IntoJs for u64 { fn into_js(self) -> JsValue { unsafe { u64_js(self) } } }
impl IntoJs for i64 { fn into_js(self) -> JsValue { unsafe { i64_js(self) } } }
impl IntoJs for u128 { fn into_js(self) -> JsValue { unsafe { u128_js(self) } } }
impl IntoJs for i128 { fn into_js(self) -> JsValue { unsafe { i128_js(self) } } }
impl IntoJs for char { fn into_js(self) -> JsValue { unsafe { char_js(self as u32) } } }
impl IntoJs for String { fn into_js(self) -> JsValue { JsValue::from_str(&self) } }
impl IntoJs for &str { fn into_js(self) -> JsValue { JsValue::from_str(self) } }
impl IntoJs for &String { fn into_js(self) -> JsValue { JsValue::from_str(self) } }
/// None is undefined
impl<T: IntoJs> IntoJs for Option<T> { fn into_js(self) -> JsValue { match self { Some(v) => v.into_js(), None => JsValue::undefined() } } }
impl IntoJs for Vec<JsValue> { fn into_js(self) -> JsValue { unsafe { values_js(&self) } } }

/// An exported function's result: a value, or a `Result` whose `Err` is thrown (`E: Into<JsValue>`, as in wasm-bindgen)
pub trait ReturnJs { fn ret(self) -> Result<JsValue, JsValue>; }
impl<T: IntoJs> ReturnJs for T { fn ret(self) -> Result<JsValue, JsValue> { Ok(self.into_js()) } }
impl<T: IntoJs, E: Into<JsValue>> ReturnJs for Result<T, E> { fn ret(self) -> Result<JsValue, JsValue> { self.map(IntoJs::into_js).map_err(Into::into) } }

/// For a getter of a `pub` field: the field must be `Copy` (`getter_with_clone` clones it instead), as in wasm-bindgen
pub fn copy<T: Copy>(t: &T) -> T { *t }

// ---- exported structs

pub struct Slot<T>(RefCell<Option<T>>);

/// A Rust value as a new object of its exported JS class
pub fn wrap<T: 'static>(v: T, class: &str) -> JsValue {
    let p = Box::into_raw(Box::new(Slot(RefCell::new(Some(v))))) as *mut ();
    unsafe { make_wrapper(class, JsValue(p)) }
}
fn slot<T: 'static>(v: &JsValue, class: &'static str) -> Result<&'static Slot<T>, ArgErr> {
    let raw = unsafe { raw_of(class, v) };
    if raw.is_null() { return Err(ArgErr::expected(class)) }
    Ok(unsafe { &*(raw.0 as *const Slot<T>) })
}
pub fn borrow<T: 'static>(v: &JsValue, class: &'static str) -> Result<Ref<'static, T>, ArgErr> {
    let r = slot::<T>(v, class)?.0.try_borrow().map_err(|_| ArgErr::busy(class))?;
    Ref::filter_map(r, |o| o.as_ref()).map_err(|_| ArgErr::moved(class))
}
pub fn borrow_mut<T: 'static>(v: &JsValue, class: &'static str) -> Result<RefMut<'static, T>, ArgErr> {
    let r = slot::<T>(v, class)?.0.try_borrow_mut().map_err(|_| ArgErr::busy(class))?;
    RefMut::filter_map(r, |o| o.as_mut()).map_err(|_| ArgErr::moved(class))
}
pub fn take<T: 'static>(v: &JsValue, class: &'static str) -> Result<T, ArgErr> {
    let mut r = slot::<T>(v, class)?.0.try_borrow_mut().map_err(|_| ArgErr::busy(class))?;
    r.take().ok_or(ArgErr::moved(class))
}
