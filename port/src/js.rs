//! The web side's link to JS (limonite only): a JS value, Rust values and closures as JS values, and thrown values
//! across the boundary.
#![allow(unused_variables, improper_ctypes, clashing_extern_declarations)]
use crate::thrown::Thrown;

/// Any JS value (including `null` and `undefined`), held as it is.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Js(*mut ());

/// A Rust value as a JS value, and back: the backend's representation is already a JS value, so both are free.
#[unsafe(link_section = "js:wrap")]
#[inline(never)]
pub fn wrap<T>(x: T) -> Js { unreachable!() }
#[unsafe(link_section = "js:unwrap")]
#[inline(never)]
pub fn unwrap<T>(x: Js) -> T { unreachable!() }
/// a JS string with the same text, and back
#[unsafe(link_section = "js:text")]
#[inline(never)]
pub fn text(s: &str) -> Js { unreachable!() }
#[unsafe(link_section = "js:string")]
#[inline(never)]
pub fn string(v: Js) -> String { unreachable!() }
/// A copy of the Rust value a JS value holds, which stays where it is (JS may hand the same value to several callbacks)
pub fn cloned<T: Clone>(x: Js) -> T { let t = core::mem::ManuallyDrop::new(unwrap::<T>(x)); (*t).clone() }

/// A Rust closure as a JS function of no argument, or of one
#[unsafe(link_section = "js:closure0")]
#[inline(never)]
pub fn closure0<R, F: FnMut() -> R + 'static>(f: F) -> Js { unreachable!() }
#[unsafe(link_section = "js:closure1")]
#[inline(never)]
pub fn closure1<A, R, F: FnMut(A) -> R + 'static>(f: F) -> Js { unreachable!() }
/// A Rust `FnOnce` as a JS function JS calls once
pub fn once0<F: FnOnce() + 'static>(f: F) -> Js { let mut f = Some(f); closure0(move || if let Some(f) = f.take() { f() }) }

/// A value thrown by JS code, carried through Rust code as a `Thrown`
#[derive(Clone, Copy)]
pub struct JsThrown(pub Js);
impl core::fmt::Debug for JsThrown {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { write!(f, "{}", unsafe { describe(self.0) }) }
}

// Boxes (a Rust value or a thrown Rust value that went out to JS) are recognised by membership of one WeakSet, never
// by probing the object (`k in v`): a probe would run a proxy's traps.
unsafe extern "C" {
    #[link_name = "js:const = new WeakSet()"]
    fn boxes() -> Js;
    #[link_name = "js:= (($0, s) => (s.add($0), $0))({ \"@port/rust\": $0 }, $1)"]
    fn rust_box_in(t: Js, set: Js) -> Js;
    #[link_name = "js:= (($0, s) => (s.add($0), $0))({ \"@port/value\": $0 }, $1)"]
    fn value_box_in(t: Js, set: Js) -> Js;
    #[link_name = "js:= $1.has($0) && \"@port/rust\" in $0"]
    fn is_rust_box_in(v: Js, set: Js) -> bool;
    #[link_name = "js:= $1.has($0) && \"@port/value\" in $0"]
    fn is_value_box_in(v: Js, set: Js) -> bool;
    #[link_name = "js:= ($1[\"@port/rust\"] = $2, $0.add($1), $1)"]
    fn mark_in(set: Js, target: Js, t: Js) -> Js;
    #[link_name = "js:= $0[\"@port/rust\"]"]
    fn rust_unbox(v: Js) -> Js;
    #[link_name = "js:= (() => { try { return String($0); } catch { return Object.prototype.toString.call($0); } })()"]
    fn describe(v: Js) -> String;
    #[link_name = "js:= $0[\"@port/value\"]"]
    fn value_unbox(v: Js) -> Js;
}
// Throw boxes: an exception caught where Rust calls into JS (`Reflect.set` on a proxy whose trap throws), kept as a
// value until Rust turns it into `Err`. They are told apart by membership of one WeakSet that every copy of port
// shares (a symbol in the global registry), looked up once per module rather than at every call. A call that may
// throw goes through `tryN`, one function per module, rather than a new closure each time.
unsafe extern "C" {
    #[link_name = "js:const = (globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet())"]
    pub(crate) fn throw_boxes() -> Js;
    #[link_name = "js:= (($0, s) => (s.add($0), $0))({ \"@port/throw\": $0 }, $1)"]
    fn throw_box_in(e: Js, set: Js) -> Js;
    #[link_name = "js:= $1.has($0)"]
    fn threw_in(r: Js, set: Js) -> bool;
    #[link_name = "js:const = ((s) => (f, a) => { try { return f(a); } catch (e) { const x = { \"@port/throw\": e }; s.add(x); return x; } })(globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet())"]
    pub(crate) fn try1() -> Js;
    #[link_name = "js:const = ((s) => (f, a, b) => { try { return f(a, b); } catch (e) { const x = { \"@port/throw\": e }; s.add(x); return x; } })(globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet())"]
    pub(crate) fn try2() -> Js;
    #[link_name = "js:const = ((s) => (f, a, b, c) => { try { return f(a, b, c); } catch (e) { const x = { \"@port/throw\": e }; s.add(x); return x; } })(globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet())"]
    pub(crate) fn try3() -> Js;
    #[link_name = "js:const = ((s) => (f, a, b, c, d) => { try { return f(a, b, c, d); } catch (e) { const x = { \"@port/throw\": e }; s.add(x); return x; } })(globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet())"]
    pub(crate) fn try4() -> Js;
}
/// A JS exception as a throw box (what a Rust callback returns for JS to throw)
pub(crate) unsafe fn throw_box(e: Js) -> Js { throw_box_in(e, throw_boxes()) }
/// Whether a call's result is a throw box
pub(crate) unsafe fn threw(r: Js) -> bool { threw_in(r, throw_boxes()) }

unsafe fn rust_box(t: Js) -> Js { rust_box_in(t, boxes()) }
unsafe fn value_box(t: Js) -> Js { value_box_in(t, boxes()) }
unsafe fn is_rust_box(v: Js) -> bool { is_rust_box_in(v, boxes()) }
unsafe fn is_value_box(v: Js) -> bool { is_value_box_in(v, boxes()) }
/// Makes a JS object (an Error instance, say) stand for a thrown Rust value: when JS throws it back, it is that value.
pub fn mark_thrown(target: Js, e: &Thrown) -> Js { unsafe { mark_in(boxes(), target, wrap(e.clone())) } }

/// A thrown value as the JS value to throw: JS's own as it came; a Rust one as the bindings' converter makes it (see
/// [`set_thrown_out`]), else boxed (so it comes back as the same value)
pub fn thrown_to_js(e: Thrown) -> Js {
    match e.downcast_ref::<JsThrown>() {
        Some(j) => j.0,
        None => {
            if let Some(f) = THROWN_OUT.with(|c| c.get()) { if let Some(j) = f(&e) { return j } }
            unsafe { rust_box(wrap(e)) }
        }
    }
}
crate::thread_local! { static THROWN_OUT: core::cell::Cell<Option<fn(&Thrown) -> Option<Js>>> = core::cell::Cell::new(None); }
/// Bindings that give Rust errors a JS form (an `Error` subclass instance, made to stand for the Rust value with
/// [`mark_thrown`]) install it here, so a Rust error thrown into JS anywhere (a proxy trap, a function value, a
/// rejection) crosses in that form. `None` from the converter: the default box.
pub fn set_thrown_out(f: fn(&Thrown) -> Option<Js>) { THROWN_OUT.with(|c| c.set(Some(f))) }
/// A JS value something threw (a promise's rejection), as a `Thrown`
/// (the same JS object thrown again is the same `Thrown`, so identity checks such as "report once" hold)
pub fn thrown_from_js(v: Js) -> Thrown {
    if unsafe { is_rust_box(v) } { return cloned::<Thrown>(unsafe { rust_unbox(v) }) }
    unsafe extern "C" {
        #[link_name = "js:= $0 !== null && (typeof $0 === \"object\" || typeof $0 === \"function\")"] fn is_obj(v: Js) -> bool;
        #[link_name = "js:const = new WeakMap()"] fn cache() -> Js;
        #[link_name = "js:= $0.has($1)"] fn has(m: Js, k: Js) -> bool;
        #[link_name = "js:= $0.get($1)"] fn get(m: Js, k: Js) -> Js;
        #[link_name = "js:= ($0.set($1, $2), undefined)"] fn set(m: Js, k: Js, v: Js);
    }
    if !unsafe { is_obj(v) } { return Thrown::new(JsThrown(v)) }
    let m = unsafe { cache() };
    if unsafe { has(m, v) } { return cloned::<Thrown>(unsafe { get(m, v) }) }
    let t = Thrown::new(JsThrown(v));
    unsafe { set(m, v, wrap(t.clone())) }
    t
}

// ---- JS values as `Value`s, for code that meets JS callers (bindings)

/// Any JS value, as a `Value`'s type: what a value from JS code is inside Rust code. Compared with `===`.
#[derive(Clone, Copy)]
pub struct JsAny(pub Js);
impl PartialEq for JsAny {
    fn eq(&self, other: &JsAny) -> bool { unsafe extern "C" { #[link_name = "js:= $0 === $1"] fn eq(a: Js, b: Js) -> bool; } unsafe { eq(self.0, other.0) } }
}
/// a value from JS as a `Value`: a Rust value that went out boxed comes back as itself, anything else is a `JsAny`
/// (`undefined` arrives as `Value::undefined()`, which Rust code tests for)
pub fn value_from_js(v: Js) -> crate::obj::Value {
    unsafe extern "C" { #[link_name = "js:= $0 === undefined"] fn is_undef(v: Js) -> bool; }
    if unsafe { is_undef(v) } { return crate::obj::Value::undefined() }
    unsafe extern "C" { #[link_name = "js:= $0 === null"] fn is_null_(v: Js) -> bool; }
    if unsafe { is_null_(v) } { return crate::obj::Value::null() }
    if unsafe { is_value_box(v) } { cloned::<crate::obj::Value>(unsafe { value_unbox(v) }) } else { crate::obj::Value::with_eq(JsAny(v)) }
}
/// a `Value` for JS: a `JsAny` as the JS value it is; `undefined`, Rust numbers, booleans and strings as the JS
/// values they are; anything else boxed (so it comes back as itself). A Rust object cannot cross as itself: types
/// are erased on the web, and a transparent newtype is the very object it wraps (`Accessor(node)` and `node`), so
/// the object alone does not say which `Value` it was.
pub fn value_to_js(v: &crate::obj::Value) -> Js {
    use crate::obj::Value;
    if v.is::<JsAny>() { return v.get::<JsAny>().0 }
    // JS objects, keys and symbols as themselves
    if v.is::<crate::object::Object>() { return v.get::<crate::object::Object>().raw() }
    if v.is::<crate::object::PropertyKey>() { return v.get::<crate::object::PropertyKey>().raw() }
    if v.is::<crate::object::Symbol>() { return crate::collections::Key::to_js(&v.get::<crate::object::Symbol>()) }
    // a thrown value crosses as thrown values do (JS's own as itself)
    if v.is::<Thrown>() { return thrown_to_js(v.get::<Thrown>()) }
    if v.is_null() { return v.raw_js() }
    if v.is_undefined() || v.is::<f64>() || v.is::<i32>() || v.is::<u32>() || v.is::<bool>() || v.is::<f32>() || v.is::<u8>() || v.is::<i8>() || v.is::<u16>() || v.is::<i16>() || v.is::<usize>() || v.is::<isize>() {
        return v.raw_js()
    }
    if v.is::<String>() { return text(&v.get::<String>()) }
    if v.is::<&'static str>() { return text(v.get::<&'static str>()) }
    let _ = Value::undefined;
    unsafe { value_box(wrap(v.clone())) }
}
/// how a promise or a collection holds a `T` as a JS value: a `Value` crosses as `value_to_js` (so a JS caller sees
/// plain JS values), anything else as it is
pub fn enc<T: 'static>(x: T) -> Js {
    let b: Box<dyn core::any::Any> = Box::new(x);
    match b.downcast::<crate::obj::Value>() { Ok(v) => value_to_js(&v), Err(b) => wrap(*b.downcast::<T>().ok().unwrap()) }
}
pub fn dec<T: Clone + 'static>(v: Js) -> T {
    if core::any::TypeId::of::<T>() == core::any::TypeId::of::<crate::obj::Value>() {
        let b: Box<dyn core::any::Any> = Box::new(value_from_js(v));
        *b.downcast::<T>().ok().unwrap()
    } else { cloned::<T>(v) }
}
