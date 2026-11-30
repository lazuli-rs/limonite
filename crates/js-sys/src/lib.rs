//! limonite drop-in for `js-sys` 0.3: JS built-ins, each a newtype over the JS value. `Date` is written out by hand;
//! the rest is declared with `#[wasm_bindgen] extern` blocks, generic as in js-sys 0.3.107 (`Promise<T>`,
//! `Array<T>`), which web-sys names in its signatures. Covered: the types web-sys uses and their common methods. See
//! crates/README.md.
// (an extern block here is a JS template, typed by each declaration: `str`, `String` and one template declared with two
// signatures are what it means, not FFI mistakes)
#![allow(improper_ctypes, clashing_extern_declarations)]
use wasm_bindgen::prelude::*;
use wasm_bindgen::{JsCast, JsValue};

/// A JS `Date`.
#[repr(transparent)]
#[derive(Clone, Debug, PartialEq)]
pub struct Date { obj: JsValue }

unsafe extern "C" {
    #[link_name = "js:new#Date"]
    fn date_new0() -> Date;
    #[link_name = "js:new#Date"]
    fn date_new(init: &JsValue) -> Date;
    #[link_name = "js:= new Date($0, $1)"]
    fn date_ym(y: u32, m: i32) -> Date;
    #[link_name = "js:= new Date($0, $1, $2)"]
    fn date_ymd(y: u32, m: i32, d: i32) -> Date;
    #[link_name = "js:= new Date($0, $1, $2, $3)"]
    fn date_ymdh(y: u32, m: i32, d: i32, h: i32) -> Date;
    #[link_name = "js:= new Date($0, $1, $2, $3, $4)"]
    fn date_ymdhm(y: u32, m: i32, d: i32, h: i32, mi: i32) -> Date;
    #[link_name = "js:= new Date($0, $1, $2, $3, $4, $5)"]
    fn date_ymdhms(y: u32, m: i32, d: i32, h: i32, mi: i32, s: i32) -> Date;
    #[link_name = "js:= new Date($0, $1, $2, $3, $4, $5, $6)"]
    fn date_ymdhmsm(y: u32, m: i32, d: i32, h: i32, mi: i32, s: i32, ms: i32) -> Date;
    #[link_name = "js:#Date.now"]
    fn now_() -> f64;
    #[link_name = "js:#Date.UTC"]
    fn utc_(y: f64, m: f64) -> f64;
    #[link_name = "js:#Date.parse"]
    fn parse_(s: &str) -> f64;
    #[link_name = "js:.getTime"]
    fn get_time_(d: &Date) -> f64;
    #[link_name = "js:.getTimezoneOffset"]
    fn tz_(d: &Date) -> f64;
    #[link_name = "js:.getFullYear"]
    fn year_(d: &Date) -> u32;
    #[link_name = "js:.getMonth"]
    fn month_(d: &Date) -> u32;
    #[link_name = "js:.getDate"]
    fn day_(d: &Date) -> u32;
    #[link_name = "js:.getDay"]
    fn weekday_(d: &Date) -> u32;
    #[link_name = "js:.getHours"]
    fn hours_(d: &Date) -> u32;
    #[link_name = "js:.getMinutes"]
    fn minutes_(d: &Date) -> u32;
    #[link_name = "js:.getSeconds"]
    fn seconds_(d: &Date) -> u32;
    #[link_name = "js:.getMilliseconds"]
    fn ms_(d: &Date) -> u32;
    #[link_name = "js:.getUTCFullYear"]
    fn utc_year_(d: &Date) -> u32;
    #[link_name = "js:.getUTCMonth"]
    fn utc_month_(d: &Date) -> u32;
    #[link_name = "js:.getUTCDate"]
    fn utc_day_(d: &Date) -> u32;
    #[link_name = "js:.getUTCHours"]
    fn utc_hours_(d: &Date) -> u32;
    #[link_name = "js:.getUTCMinutes"]
    fn utc_minutes_(d: &Date) -> u32;
    #[link_name = "js:.getUTCSeconds"]
    fn utc_seconds_(d: &Date) -> u32;
    #[link_name = "js:.toISOString"]
    fn iso_(d: &Date) -> String;
    #[link_name = "js:= $0 instanceof Date"]
    fn is_date(v: &JsValue) -> bool;
}

impl Date {
    pub fn new_0() -> Date { unsafe { date_new0() } }
    pub fn new(init: &JsValue) -> Date { unsafe { date_new(init) } }
    pub fn new_with_year_month(year: u32, month: i32) -> Date { unsafe { date_ym(year, month) } }
    pub fn new_with_year_month_day(year: u32, month: i32, day: i32) -> Date { unsafe { date_ymd(year, month, day) } }
    pub fn new_with_year_month_day_hr(year: u32, month: i32, day: i32, hr: i32) -> Date { unsafe { date_ymdh(year, month, day, hr) } }
    pub fn new_with_year_month_day_hr_min(year: u32, month: i32, day: i32, hr: i32, min: i32) -> Date { unsafe { date_ymdhm(year, month, day, hr, min) } }
    pub fn new_with_year_month_day_hr_min_sec(year: u32, month: i32, day: i32, hr: i32, min: i32, sec: i32) -> Date { unsafe { date_ymdhms(year, month, day, hr, min, sec) } }
    pub fn new_with_year_month_day_hr_min_sec_milli(year: u32, month: i32, day: i32, hr: i32, min: i32, sec: i32, milli: i32) -> Date { unsafe { date_ymdhmsm(year, month, day, hr, min, sec, milli) } }
    pub fn now() -> f64 { unsafe { now_() } }
    pub fn utc(year: f64, month: f64) -> f64 { unsafe { utc_(year, month) } }
    pub fn parse(date: &str) -> f64 { unsafe { parse_(date) } }
    pub fn get_time(&self) -> f64 { unsafe { get_time_(self) } }
    pub fn value_of(&self) -> f64 { self.get_time() }
    pub fn get_timezone_offset(&self) -> f64 { unsafe { tz_(self) } }
    pub fn get_full_year(&self) -> u32 { unsafe { year_(self) } }
    pub fn get_month(&self) -> u32 { unsafe { month_(self) } }
    pub fn get_date(&self) -> u32 { unsafe { day_(self) } }
    pub fn get_day(&self) -> u32 { unsafe { weekday_(self) } }
    pub fn get_hours(&self) -> u32 { unsafe { hours_(self) } }
    pub fn get_minutes(&self) -> u32 { unsafe { minutes_(self) } }
    pub fn get_seconds(&self) -> u32 { unsafe { seconds_(self) } }
    pub fn get_milliseconds(&self) -> u32 { unsafe { ms_(self) } }
    pub fn get_utc_full_year(&self) -> u32 { unsafe { utc_year_(self) } }
    pub fn get_utc_month(&self) -> u32 { unsafe { utc_month_(self) } }
    pub fn get_utc_date(&self) -> u32 { unsafe { utc_day_(self) } }
    pub fn get_utc_hours(&self) -> u32 { unsafe { utc_hours_(self) } }
    pub fn get_utc_minutes(&self) -> u32 { unsafe { utc_minutes_(self) } }
    pub fn get_utc_seconds(&self) -> u32 { unsafe { utc_seconds_(self) } }
    /// Like js-sys, a `JsString`; here a Rust `String`, which is what callers convert it to.
    pub fn to_iso_string(&self) -> String { unsafe { iso_(self) } }
}

impl AsRef<JsValue> for Date { fn as_ref(&self) -> &JsValue { &self.obj } }
impl wasm_bindgen::JsArg for Date { fn __limonite_to_js(self) -> JsValue { self.obj } }
impl wasm_bindgen::JsReturn for Date { fn __limonite_from_js(obj: JsValue) -> Date { Date { obj } } }
impl From<Date> for JsValue { fn from(d: Date) -> JsValue { d.obj } }
impl JsCast for Date {
    fn instanceof(val: &JsValue) -> bool { unsafe { is_date(val) } }
    fn unchecked_from_js(val: JsValue) -> Date { Date { obj: val } }
    fn unchecked_from_js_ref(val: &JsValue) -> &Date { unsafe { &*(val as *const JsValue as *const Date) } }
}


#[wasm_bindgen]
extern "C" {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Object;
    #[wasm_bindgen(constructor)]
    pub fn new() -> Object;
    #[wasm_bindgen(static_method_of = Object)]
    pub fn keys(o: &Object) -> Array;
    #[wasm_bindgen(static_method_of = Object)]
    pub fn values(o: &Object) -> Array;
    #[wasm_bindgen(static_method_of = Object)]
    pub fn entries(o: &Object) -> Array;
    #[wasm_bindgen(static_method_of = Object)]
    pub fn assign(target: &Object, source: &Object) -> Object;
    #[wasm_bindgen(static_method_of = Object)]
    pub fn freeze(o: &Object) -> Object;
    #[wasm_bindgen(method, js_name = hasOwnProperty)]
    pub fn has_own_property(this: &Object, property: &JsValue) -> bool;
    #[wasm_bindgen(method, js_name = toString)]
    pub fn to_string(this: &Object) -> JsString;

    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Function<F = fn() -> JsValue>;
    #[wasm_bindgen(constructor)]
    pub fn new_no_args(body: &str) -> Function;
    #[wasm_bindgen(constructor)]
    pub fn new_with_args(args: &str, body: &str) -> Function;
    #[wasm_bindgen(method, catch, js_name = call)]
    pub fn call0(this: &Function, context: &JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch, js_name = call)]
    pub fn call1(this: &Function, context: &JsValue, arg1: &JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch, js_name = call)]
    pub fn call2(this: &Function, context: &JsValue, arg1: &JsValue, arg2: &JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch, js_name = call)]
    pub fn call3(this: &Function, context: &JsValue, arg1: &JsValue, arg2: &JsValue, arg3: &JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn apply(this: &Function, context: &JsValue, args: &Array) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method)]
    pub fn bind(this: &Function, context: &JsValue) -> Function;
    #[wasm_bindgen(method, getter)]
    pub fn length(this: &Function) -> u32;
    #[wasm_bindgen(method, getter)]
    pub fn name(this: &Function) -> JsString;

    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Array<T = JsValue>;
    #[wasm_bindgen(constructor)]
    pub fn new() -> Array;
    #[wasm_bindgen(constructor)]
    pub fn new_with_length(len: u32) -> Array;
    #[wasm_bindgen(static_method_of = Array)]
    pub fn from(v: &JsValue) -> Array;
    #[wasm_bindgen(static_method_of = Array, js_name = isArray)]
    pub fn is_array(v: &JsValue) -> bool;
    #[wasm_bindgen(method, getter)]
    pub fn length(this: &Array<T>) -> u32;
    #[wasm_bindgen(method, indexing_getter)]
    pub fn get(this: &Array<T>, index: u32) -> T;
    #[wasm_bindgen(method, indexing_setter)]
    pub fn set(this: &Array<T>, index: u32, value: T);
    #[wasm_bindgen(method)]
    pub fn push(this: &Array<T>, value: &T) -> u32;
    #[wasm_bindgen(method)]
    pub fn pop(this: &Array<T>) -> T;
    #[wasm_bindgen(method)]
    pub fn shift(this: &Array<T>) -> T;
    #[wasm_bindgen(method)]
    pub fn unshift(this: &Array<T>, value: &T) -> u32;
    #[wasm_bindgen(method)]
    pub fn includes(this: &Array<T>, value: &T, from_index: i32) -> bool;
    #[wasm_bindgen(method, js_name = indexOf)]
    pub fn index_of(this: &Array<T>, value: &T, from_index: i32) -> i32;
    #[wasm_bindgen(method)]
    pub fn join(this: &Array<T>, delimiter: &str) -> JsString;
    #[wasm_bindgen(method)]
    pub fn slice(this: &Array<T>, start: u32, end: u32) -> Array<T>;
    #[wasm_bindgen(method)]
    pub fn concat(this: &Array<T>, other: &Array<T>) -> Array<T>;
    #[wasm_bindgen(method)]
    pub fn reverse(this: &Array<T>) -> Array<T>;

    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type ArrayTuple<T = (JsValue,)>;
    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Iterator<T = JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn next(this: &Iterator<T>) -> Result<IteratorNext<T>, JsValue>;
    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type IteratorNext<T = JsValue>;
    #[wasm_bindgen(method, getter)]
    pub fn done(this: &IteratorNext<T>) -> bool;
    #[wasm_bindgen(method, getter)]
    pub fn value(this: &IteratorNext<T>) -> T;
    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type AsyncIterator<T = JsValue>;
    #[wasm_bindgen(method, catch)]
    pub fn next(this: &AsyncIterator<T>) -> Result<Promise, JsValue>;
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type JsNullable<T = JsValue>;
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Undefined;

    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Promise<T = JsValue, E = JsValue>;
    #[wasm_bindgen(static_method_of = Promise)]
    pub fn resolve(value: &JsValue) -> Promise;
    #[wasm_bindgen(static_method_of = Promise)]
    pub fn reject(reason: &JsValue) -> Promise;
    #[wasm_bindgen(static_method_of = Promise)]
    pub fn all(values: &JsValue) -> Promise;
    #[wasm_bindgen(method)]
    pub fn then(this: &Promise<T, E>, on_fulfilled: &Function) -> Promise;
    #[wasm_bindgen(method, js_name = then)]
    pub fn then2(this: &Promise<T, E>, on_fulfilled: &Function, on_rejected: &Function) -> Promise;
    #[wasm_bindgen(method)]
    pub fn catch(this: &Promise<T, E>, on_rejected: &Function) -> Promise;

    #[wasm_bindgen(extends = Object, js_name = String, is_type_of = JsValue::is_string)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type JsString;
    #[wasm_bindgen(method, getter)]
    pub fn length(this: &JsString) -> u32;
    #[wasm_bindgen(method, js_name = toUpperCase)]
    pub fn to_upper_case(this: &JsString) -> JsString;
    #[wasm_bindgen(method, js_name = toLowerCase)]
    pub fn to_lower_case(this: &JsString) -> JsString;
    #[wasm_bindgen(method)]
    pub fn concat(this: &JsString, other: &JsValue) -> JsString;
    /// the UTF-16 unit at `i` (NaN past the end, as in JS)
    #[wasm_bindgen(method, js_name = charCodeAt)]
    pub fn char_code_at(this: &JsString, i: u32) -> f64;

    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Map;
    #[wasm_bindgen(constructor)]
    pub fn new() -> Map;
    #[wasm_bindgen(method)]
    pub fn get(this: &Map, key: &JsValue) -> JsValue;
    #[wasm_bindgen(method)]
    pub fn set(this: &Map, key: &JsValue, value: &JsValue) -> Map;
    #[wasm_bindgen(method)]
    pub fn has(this: &Map, key: &JsValue) -> bool;
    #[wasm_bindgen(method)]
    pub fn delete(this: &Map, key: &JsValue) -> bool;
    #[wasm_bindgen(method)]
    pub fn clear(this: &Map);
    #[wasm_bindgen(method, getter)]
    pub fn size(this: &Map) -> u32;

    #[wasm_bindgen(extends = Object, is_type_of = is_number)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Number;
    #[wasm_bindgen(method, js_name = valueOf)]
    pub fn value_of(this: &Number) -> f64;
    #[wasm_bindgen(extends = Object, is_type_of = is_boolean)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Boolean;
    #[wasm_bindgen(method, js_name = valueOf)]
    pub fn value_of(this: &Boolean) -> bool;
    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type BigInt;

    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type Error;
    #[wasm_bindgen(constructor)]
    pub fn new(message: &str) -> Error;
    #[wasm_bindgen(method, getter)]
    pub fn message(this: &Error) -> JsString;
    #[wasm_bindgen(method, getter)]
    pub fn name(this: &Error) -> JsString;

    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type ArrayBuffer;
    #[wasm_bindgen(constructor)]
    pub fn new(length: u32) -> ArrayBuffer;
    #[wasm_bindgen(method, getter, js_name = byteLength)]
    pub fn byte_length(this: &ArrayBuffer) -> u32;
    #[wasm_bindgen(extends = Object)]
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub type DataView;
    #[wasm_bindgen(constructor)]
    pub fn new(buffer: &ArrayBuffer, byte_offset: usize, byte_length: usize) -> DataView;
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = Reflect, catch, js_name = get)]
    fn reflect_get(target: &JsValue, key: &JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = Reflect, catch, js_name = set)]
    fn reflect_set(target: &JsValue, key: &JsValue, value: &JsValue) -> Result<bool, JsValue>;
    #[wasm_bindgen(js_namespace = Reflect, catch, js_name = has)]
    fn reflect_has(target: &JsValue, key: &JsValue) -> Result<bool, JsValue>;
    #[wasm_bindgen(js_namespace = JSON, catch, js_name = parse)]
    fn json_parse(text: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = JSON, catch, js_name = stringify)]
    fn json_stringify(v: &JsValue) -> Result<JsString, JsValue>;
    #[wasm_bindgen(thread_local_v2, js_name = globalThis)]
    static GLOBAL: Object;
}

// as js-sys: a JS number or boolean, primitive or not, is a `Number` or `Boolean`
fn is_number(v: &JsValue) -> bool { v.as_f64().is_some() || Number::instanceof(v) }
fn is_boolean(v: &JsValue) -> bool { v.as_bool().is_some() || Boolean::instanceof(v) }

/// The global object (`globalThis`).
pub fn global() -> Object { GLOBAL.with(Clone::clone) }

/// `Reflect`: properties by key.
#[allow(non_snake_case)]
pub mod Reflect {
    use super::*;
    pub fn get(target: &JsValue, key: &JsValue) -> Result<JsValue, JsValue> { reflect_get(target, key) }
    pub fn set(target: &JsValue, key: &JsValue, value: &JsValue) -> Result<bool, JsValue> { reflect_set(target, key, value) }
    pub fn has(target: &JsValue, key: &JsValue) -> Result<bool, JsValue> { reflect_has(target, key) }
}
/// `JSON`.
#[allow(non_snake_case)]
pub mod JSON {
    use super::*;
    pub fn parse(text: &str) -> Result<JsValue, JsValue> { json_parse(text) }
    pub fn stringify(v: &JsValue) -> Result<JsString, JsValue> { json_stringify(v) }
}

impl<T: JsCast> Array<T> {
    /// The elements, read one by one
    pub fn iter(&self) -> impl core::iter::Iterator<Item = T> + '_ { (0..self.length()).map(move |i| self.get(i)) }
    pub fn to_vec(&self) -> Vec<T> { self.iter().collect() }
}
impl From<&str> for JsString { fn from(s: &str) -> JsString { JsString::unchecked_from_js(JsValue::from_str(s)) } }
impl From<String> for JsString { fn from(s: String) -> JsString { JsString::unchecked_from_js(JsValue::from_str(&s)) } }
impl From<JsString> for String { fn from(s: JsString) -> String { JsValue::from(s).as_string().unwrap_or_default() } }
impl core::fmt::Display for JsString { fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { f.write_str(&String::from(self.clone())) } }
impl PartialEq<str> for JsString { fn eq(&self, o: &str) -> bool { String::from(self.clone()) == o } }
impl PartialEq<&str> for JsString { fn eq(&self, o: &&str) -> bool { String::from(self.clone()) == *o } }
impl JsString {
    pub fn as_string(&self) -> Option<String> { JsValue::from(self.clone()).as_string() }
    /// its UTF-16 units, as JS sees them (lone surrogates too)
    pub fn iter(&self) -> impl ExactSizeIterator<Item = u16> + DoubleEndedIterator + '_ { (0..self.length()).map(move |i| self.char_code_at(i) as u16) }
    /// whether it has no lone surrogates, so converting it to a `String` loses nothing
    pub fn is_valid_utf16(&self) -> bool { core::char::decode_utf16(self.iter()).all(|c| c.is_ok()) }
}
impl From<f64> for Number { fn from(n: f64) -> Number { Number::unchecked_from_js(JsValue::from_f64(n)) } }
impl From<bool> for Boolean { fn from(b: bool) -> Boolean { Boolean::unchecked_from_js(JsValue::from_bool(b)) } }

// ---- typed arrays: the JS typed array itself; copies to and from Rust slices and vectors

macro_rules! typed {
    ($name:ident, $t:ty, $js:literal) => {
        #[wasm_bindgen]
        extern "C" {
            #[wasm_bindgen(extends = Object, js_name = $js)]
            #[derive(Clone, Debug, PartialEq, Eq)]
            pub type $name;
            #[wasm_bindgen(constructor)]
            pub fn new(v: &JsValue) -> $name;
            #[wasm_bindgen(constructor)]
            pub fn new_with_length(length: u32) -> $name;
            #[wasm_bindgen(method, getter)]
            pub fn length(this: &$name) -> u32;
            #[wasm_bindgen(method, getter)]
            pub fn buffer(this: &$name) -> ArrayBuffer;
            #[wasm_bindgen(method, indexing_getter)]
            pub fn get_index(this: &$name, index: u32) -> $t;
            #[wasm_bindgen(method, indexing_setter)]
            pub fn set_index(this: &$name, index: u32, value: $t);
            #[wasm_bindgen(method)]
            pub fn subarray(this: &$name, begin: u32, end: u32) -> $name;
            #[wasm_bindgen(method)]
            pub fn fill(this: &$name, value: $t, start: u32, end: u32) -> $name;
        }
        impl $name {
            /// A new typed array with a copy of the slice
            pub fn from(src: &[$t]) -> $name { let a = $name::new_with_length(src.len() as u32); a.copy_from(src); a }
            /// Copies the slice into this array (of the same length)
            pub fn copy_from(&self, src: &[$t]) { for (i, x) in src.iter().enumerate() { self.set_index(i as u32, *x) } }
            /// Copies this array into the slice (of the same length)
            pub fn copy_to(&self, dst: &mut [$t]) { for (i, x) in dst.iter_mut().enumerate() { *x = self.get_index(i as u32) } }
            pub fn to_vec(&self) -> Vec<$t> { (0..self.length()).map(|i| self.get_index(i)).collect() }
        }
    };
}
typed!(Uint8Array, u8, "Uint8Array");
typed!(Uint8ClampedArray, u8, "Uint8ClampedArray");
typed!(Int8Array, i8, "Int8Array");
typed!(Uint16Array, u16, "Uint16Array");
typed!(Int16Array, i16, "Int16Array");
typed!(Uint32Array, u32, "Uint32Array");
typed!(Int32Array, i32, "Int32Array");
typed!(Float32Array, f32, "Float32Array");
typed!(Float64Array, f64, "Float64Array");
