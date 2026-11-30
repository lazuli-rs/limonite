//! JS objects: shared, mutable, compared by identity, freed when unreachable (cycles included).
//!
//! * [`Obj<T>`]: a reference to an object. On the web it is the JS object itself (a Rust struct already is one),
//!   copied freely. Natively it is gcmodule's `Cc<T>`: reference counted, and [`collect`] frees unreachable cycles,
//!   which the event loop runs between tasks. `T` declares what it references with [`Trace`].
//! * [`Slot<T>`]: a field JS code would assign (`node._next = x`) holding a non-`Copy` value; `Cell` serves for numbers
//!   and flags. Both are plain JS properties on the web.
//! * [`Value`]: any value, for code that does not know the type (a node's value in a graph mixing types).
//!
//! Natively, fields of `Obj`, `Slot`, `Option`, `Value`, `Func` and the collections here are traced. A `Value` holding
//! a type that can reference objects is its own node in the collector's graph (a `Cc`, shared by its clones), or for
//! a `Value::keyed` handle the handle itself, so a cycle through it is freed (PORT.md, "Tracing"). A closure's captures are invisible, except a closure made with [`Func::traced`], whose
//! captures are declared and owned by its node; a cycle through any other closure is not freed (a leak, never
//! unsafety).
use core::cell::UnsafeCell;
use core::fmt;

#[cfg(not(limonite))]
pub use gcmodule::Trace;

/// On the web nothing is traced (JS's collector sees everything); natively, gcmodule's trait.
#[cfg(limonite)]
pub trait Trace: 'static {}
#[cfg(limonite)]
impl<T: 'static + ?Sized> Trace for T {}

/// Frees unreachable cycles (natively; on the web JS's collector does). Returns how many objects it freed.
///
/// Natively it runs passes until one frees nothing: what a freed object held through an edge the collector cannot
/// see (an untraced closure's captures) is unreachable only once that object is gone.
pub fn collect() -> usize {
    #[cfg(not(limonite))]
    {
        let mut total = 0;
        loop { let n = gcmodule::collect_thread_cycles(); if n == 0 { return total } total += n }
    }
    #[cfg(limonite)]
    { 0 }
}

// ---- Obj

pub use imp::Obj;

impl<T: Trace> Obj<T> {
    /// the same object (JS's `===` on objects)
    pub fn same(&self, other: &Obj<T>) -> bool {
        // (on the web, the JS values themselves: comparing addresses of references is not possible for every `T`)
        #[cfg(limonite)]
        { #[allow(improper_ctypes)] unsafe extern "C" { #[link_name = "js:= $0 === $1"] fn eq(a: crate::js::Js, b: crate::js::Js) -> bool; } unsafe { eq(crate::js::wrap(self.clone()), crate::js::wrap(other.clone())) } }
        #[cfg(not(limonite))]
        { core::ptr::eq(&**self, &**other) }
    }
    /// identity as a number, for keys (stable while the object lives)
    pub fn addr(&self) -> usize { imp::addr(self) }
}
/// objects compare by identity, as in JS
impl<T: Trace> PartialEq for Obj<T> { fn eq(&self, other: &Self) -> bool { self.same(other) } }
impl<T: Trace> Eq for Obj<T> {}
impl<T: Trace + fmt::Debug> fmt::Debug for Obj<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(&**self, f) }
}

#[cfg(not(limonite))]
mod imp {
    use super::Trace;
    /// A reference to a JS-style object
    pub struct Obj<T: Trace>(crate::gc::Gc<T>);
    impl<T: Trace> Obj<T> { pub fn new(v: T) -> Obj<T> { Obj(crate::gc::Gc::new(v)) } }
    impl<T: Trace> Clone for Obj<T> { fn clone(&self) -> Self { Obj(self.0.clone()) } }
    impl<T: Trace> core::ops::Deref for Obj<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
    impl<T: Trace> Trace for Obj<T> {
        fn trace(&self, t: &mut gcmodule::Tracer) { self.0.trace(t) }
        fn is_type_tracked() -> bool { true }
    }
    pub fn addr<T: Trace>(o: &Obj<T>) -> usize { &**o as *const T as *const () as usize }
}

#[cfg(limonite)]
mod imp {
    use super::Trace;
    /// A reference to a JS object: the object itself
    // (a reference, which the backend represents as the object itself; a raw pointer would be a pointer object)
    pub struct Obj<T: Trace>(&'static Identity<T>);
    /// What an `Obj` points at. The backend knows this type by its path (compiler/src/rep.rs, `struct_kind`): when `T`
    /// is a JS object (a struct, an array...) it is `T` itself, at no cost; when `T` is a plain value (a number, an
    /// `Option<String>`, a one-field struct from another crate, which is kept as its field) it is an object holding
    /// it. A reference to a plain value is that value, so without it two `Obj`s holding `None` would be one object.
    #[doc(hidden)]
    pub struct Identity<T>(T);
    impl<T: Trace> Obj<T> { pub fn new(v: T) -> Obj<T> { Obj(Box::leak(Box::new(Identity(v)))) } }
    impl<T: Trace> Clone for Obj<T> { fn clone(&self) -> Self { Obj(self.0) } }
    impl<T: Trace> Copy for Obj<T> {}
    impl<T: Trace> core::ops::Deref for Obj<T> { type Target = T; fn deref(&self) -> &T { &self.0 .0 } }
    pub fn addr<T: Trace>(o: &Obj<T>) -> usize { o.0 as *const Identity<T> as *const () as usize }
}

// ---- Slot

/// A field holding a non-`Copy` value that code assigns while others hold the object (`get` clones it out).
pub struct Slot<T>(UnsafeCell<T>);
impl<T> Slot<T> {
    pub const fn new(v: T) -> Slot<T> { Slot(UnsafeCell::new(v)) }
    /// `obj.field = v`
    pub fn set(&self, v: T) { drop(self.replace(v)) }
    pub fn replace(&self, v: T) -> T { unsafe { core::mem::replace(&mut *self.0.get(), v) } }
    /// a look at the value, which must not assign this slot meanwhile
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R { f(unsafe { &*self.0.get() }) }
}
impl<T: Clone> Slot<T> {
    /// `obj.field`
    pub fn get(&self) -> T { unsafe { (*self.0.get()).clone() } }
}
impl<T: Default> Slot<T> {
    pub fn take(&self) -> T { self.replace(T::default()) }
}
impl<T: Default> Default for Slot<T> { fn default() -> Self { Slot::new(T::default()) } }
impl<T: fmt::Debug> fmt::Debug for Slot<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { self.with(|v| fmt::Debug::fmt(v, f)) }
}
#[cfg(not(limonite))]
impl<T: Trace> Trace for Slot<T> {
    fn trace(&self, t: &mut gcmodule::Tracer) { self.with(|v| v.trace(t)) }
    fn is_type_tracked() -> bool { T::is_type_tracked() }
}

// ---- Value

/// Any value. Cloning shares it, as JS shares an object; `get` gives a copy of the `T` inside.
///
/// `strict_eq` is JS's `===`: values made with [`Value::with_eq`] (numbers, strings, `Obj` handles: anything with
/// `PartialEq`) of the same type compare with it, so `1 === 1` and an object equals only itself; other values (made
/// with [`Value::new`], such as closures) are equal only to themselves.
#[derive(Clone)]
pub struct Value { v: imp_value::Inner, ty: core::any::TypeId, eq: Option<fn(&Value, &Value) -> bool> }
/// the type of `Value::undefined()`
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Undefined;
/// the type of `Value::null()`
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Null;
/// a function as a value: called with `this` and the arguments (natively; on the web it is a real JS function)
#[derive(Clone)]
pub struct FnValue(pub Func<dyn Fn(&Value, &[Value]) -> Result<Value, crate::thrown::Thrown>>);
impl PartialEq for FnValue { fn eq(&self, o: &FnValue) -> bool { self.0.same(&o.0) } }
impl Value {
    /// (natively `T: Trace` says what it references: a `T` that can reference objects is traced, see the module)
    pub fn new<T: Clone + Trace>(v: T) -> Value { Value { v: imp_value::new(v), ty: core::any::TypeId::of::<T>(), eq: None } }
    /// a value that compares with `PartialEq` (see `strict_eq`). A `Map`/`Set` keys it by value for numbers, strings
    /// and booleans, else (natively) by this `Value`'s own box: an object handle is made with [`Value::keyed`].
    pub fn with_eq<T: Clone + PartialEq + Trace>(v: T) -> Value {
        Value { v: imp_value::new(v), ty: core::any::TypeId::of::<T>(), eq: Some(|a, b| a.get::<T>() == b.get::<T>()) }
    }
    /// a value that compares with `PartialEq` and is keyed in a `Map`/`Set` as `T` keys itself: for an object handle
    /// (`Obj`, `Object`, `Symbol`), by the object, as JS keys it, so two `keyed` values of one object are one key, as
    /// they are `===`. (On the web it is `with_eq`: JS keys the object itself.)
    /// a value that compares with `PartialEq`, which the collector does not look into: for plain data (numbers, strings,
    /// structs and vectors of them), which references no objects. Natively a cycle through one is never freed (a leak,
    /// never unsafety): a value holding object handles is made with `with_eq` (`T: Trace`) instead.
    pub fn untraced_eq<T: Clone + PartialEq + 'static>(v: T) -> Value {
        Value { v: imp_value::untraced(v), ty: core::any::TypeId::of::<T>(), eq: Some(|a, b| a.get::<T>() == b.get::<T>()) }
    }
    pub fn keyed<T: crate::collections::Key + PartialEq>(v: T) -> Value {
        #[cfg(not(limonite))]
        { Value { v: imp_value::handle(v), ty: core::any::TypeId::of::<T>(), eq: Some(|a, b| a.get::<T>() == b.get::<T>()) } }
        #[cfg(limonite)]
        { Value::with_eq(v) }
    }
    /// JS's `undefined`, a value like any other (where Rust code also needs "no value at all", that is `Option::None`)
    pub fn undefined() -> Value { Value { v: imp_value::undefined(), ty: core::any::TypeId::of::<Undefined>(), eq: Some(|_, _| true) } }
    pub fn is_undefined(&self) -> bool { self.is::<Undefined>() }
    /// JS's `null`
    pub fn null() -> Value { Value { v: imp_value::null(), ty: core::any::TypeId::of::<Null>(), eq: Some(|_, _| true) } }
    pub fn is_null(&self) -> bool { self.is::<Null>() }
    /// a function value (`(this, args) => result`): on the web a real JS function JS code can call
    pub fn function(f: Func<dyn Fn(&Value, &[Value]) -> Result<Value, crate::thrown::Thrown>>) -> Value { imp_value::function(f) }
    /// `typeof v === "function"`
    pub fn is_function(&self) -> bool { imp_value::is_function(self) }
    /// `Reflect.apply(v, this, args)`: a `TypeError` when it is not a function
    pub fn call(&self, this: &Value, args: &[Value]) -> Result<Value, crate::thrown::Thrown> { imp_value::call(self, this, args) }
    /// the `T` inside: the type it was made with (a mismatch is a bug; natively it panics)
    pub fn get<T: Clone + 'static>(&self) -> T {
        // (on the web too: a wrong type would read some other value's fields, failing far from here)
        #[cfg(limonite)]
        if self.ty != core::any::TypeId::of::<T>() { panic!("port::Value holds another type than {}", core::any::type_name::<T>()) }
        imp_value::get(&self.v)
    }
    /// whether it holds a `T` (on both targets: the type is recorded)
    pub fn is<T: 'static>(&self) -> bool { self.ty == core::any::TypeId::of::<T>() }
    /// the same value (identity: clones of one `Value`; natively, `Value::keyed` handles of one object)
    pub fn same(&self, other: &Value) -> bool { imp_value::same(&self.v, &other.v) }
    /// JS's truthiness (`!!v`): for a value from JS, JS's own; for Rust numbers, booleans and strings, the same rules;
    /// any other Rust value is truthy (an object)
    pub fn truthy(&self) -> bool {
        #[cfg(limonite)]
        if self.is::<crate::js::JsAny>() { #[allow(improper_ctypes)] unsafe extern "C" { #[link_name = "js:= !!$0"] fn t(v: crate::js::Js) -> bool; } return unsafe { t(self.get::<crate::js::JsAny>().0) } }
        if self.is_undefined() || self.is_null() { return false }
        if self.is::<bool>() { return self.get::<bool>() }
        if let Some(n) = self.to_number_if_number() { return n != 0.0 && !n.is_nan() }
        if self.is::<String>() { return !self.get::<String>().is_empty() }
        true
    }
    /// JS's `Number(v)` for numbers, booleans, undefined and (on the web) values from JS; `NaN` otherwise
    pub fn to_number(&self) -> f64 {
        #[cfg(limonite)]
        if self.is::<crate::js::JsAny>() { #[allow(improper_ctypes)] unsafe extern "C" { #[link_name = "js:= Number($0)"] fn n(v: crate::js::Js) -> f64; } return unsafe { n(self.get::<crate::js::JsAny>().0) } }
        if let Some(n) = self.to_number_if_number() { return n }
        if self.is::<bool>() { return if self.get::<bool>() { 1.0 } else { 0.0 } }
        if self.is_null() { return 0.0 }
        if self.is::<String>() { return crate::num::string_to_number(&self.get::<String>()) }
        f64::NAN
    }
    /// JS's `typeof v`: for a value from JS, JS's own answer; for Rust values, a string `"string"`, a number
    /// `"number"`, a boolean `"boolean"`, `undefined` `"undefined"`, `null` `"object"`, a function value
    /// (`Value::function`) `"function"`, any other Rust value `"object"`
    pub fn type_of(&self) -> &'static str {
        #[cfg(limonite)]
        if self.is::<crate::js::JsAny>() {
            #[allow(improper_ctypes)] unsafe extern "C" { #[link_name = "js:= typeof $0"] fn t(v: crate::js::Js) -> crate::js::Js; }
            return match crate::js::string(unsafe { t(self.get::<crate::js::JsAny>().0) }).as_str() {
                "string" => "string", "number" => "number", "boolean" => "boolean", "undefined" => "undefined",
                "function" => "function", "symbol" => "symbol", "bigint" => "bigint", _ => "object",
            };
        }
        if self.is_undefined() { return "undefined" }
        if self.is::<String>() || self.is::<&'static str>() { return "string" }
        if self.to_number_if_number().is_some() { return "number" }
        if self.is::<bool>() { return "boolean" }
        if self.is_function() { return "function" }
        "object"
    }
    /// the text, when the value is a string (a Rust `String` or `&'static str`, or on the web a JS string)
    pub fn as_string(&self) -> Option<String> {
        if self.is::<String>() { return Some(self.get::<String>()) }
        if self.is::<&'static str>() { return Some(self.get::<&'static str>().to_string()) }
        #[cfg(limonite)]
        if self.type_of() == "string" { return Some(crate::js::string(self.get::<crate::js::JsAny>().0)) }
        None
    }
    fn to_number_if_number(&self) -> Option<f64> {
        macro_rules! nums { ($($t:ty)*) => { $( if self.is::<$t>() { return Some(self.get::<$t>() as f64) } )* } }
        nums!(f64 f32 u8 i8 u16 i16 u32 i32 usize isize u64 i64);
        None
    }
    /// JS's `Object.is` (SameValue): `===`, except that `NaN` is itself and `+0` is not `-0`
    pub fn object_is(&self, other: &Value) -> bool {
        match (self.js_number(), other.js_number()) {
            (Some(a), Some(b)) => if a.is_nan() && b.is_nan() { true } else { a == b && a.is_sign_negative() == b.is_sign_negative() },
            _ => self.strict_eq(other),
        }
    }
    /// the number, when the value is a JS number (a Rust number, or on the web a JS one)
    fn js_number(&self) -> Option<f64> {
        #[cfg(limonite)]
        if self.is::<crate::js::JsAny>() {
            #[allow(improper_ctypes)] unsafe extern "C" { #[link_name = "js:= typeof $0 === \"number\""] fn is_num(v: crate::js::Js) -> bool; }
            return if unsafe { is_num(self.get::<crate::js::JsAny>().0) } { Some(self.to_number()) } else { None };
        }
        self.to_number_if_number()
    }
    /// JS's `===`: strings, numbers and booleans by value, whichever side made them (a JS string from JS against a
    /// Rust `String`, a `u32` against an `f64`; `NaN` is not itself); anything else by identity, or its type's `eq`
    pub fn strict_eq(&self, other: &Value) -> bool {
        if let (Some(f), Some(_)) = (self.eq, other.eq) { if self.ty == other.ty { return f(self, other) } }
        if let (Some(a), Some(b)) = (self.js_number(), other.js_number()) { return a == b }
        match (self.type_of(), other.type_of()) {
            ("string", "string") => self.as_string() == other.as_string(),
            ("boolean", "boolean") => self.truthy() == other.truthy(),
            _ => self.same(other),
        }
    }
}
impl Default for Value { fn default() -> Self { Value::undefined() } }
impl Value {
    /// how a `Map`/`Set` keys it (see `Key for Value`)
    pub(crate) fn key_id(&self) -> crate::collections::KeyId {
        use crate::collections::KeyId;
        let num = |x: f64| KeyId::Bits(if x == 0.0 { 0 } else if x.is_nan() { f64::NAN.to_bits() } else { x.to_bits() });
        macro_rules! ints { ($($t:ty)*) => { $( if self.is::<$t>() { return num(self.get::<$t>() as f64) } )* } }
        ints!(u8 i8 u16 i16 u32 i32 usize isize);
        if self.is::<f64>() { return num(self.get::<f64>()) }
        if self.is::<f32>() { return num(self.get::<f32>() as f64) }
        if self.is::<bool>() { return KeyId::Bool(self.get::<bool>()) }
        if self.is::<String>() { return KeyId::Text(self.get::<String>()) }
        if self.is::<&'static str>() { return KeyId::Text(self.get::<&'static str>().to_string()) }
        if self.is_undefined() { return KeyId::Undefined }
        if self.is_null() { return KeyId::Text("\u{0}null".into()) }
        // a `Value::keyed` (an object handle: `===` on the object) is keyed as its type keys itself, as `strict_eq` compares
        #[cfg(not(limonite))]
        if let Some(k) = imp_value::key(&self.v) { return k }
        KeyId::Addr(imp_value::addr(&self.v))
    }
    /// the JS value inside (for a number, a boolean, undefined: the value itself)
    #[cfg(limonite)]
    pub(crate) fn raw_js(&self) -> crate::js::Js { self.v }
    #[cfg(limonite)]
    pub(crate) fn key_js(&self) -> crate::js::Js {
        if self.is::<String>() { return crate::js::text(&self.get::<String>()) }
        if self.is::<&'static str>() { return crate::js::text(self.get::<&'static str>()) }
        // numbers, booleans and undefined are themselves; objects are compared by identity, as JS keys them
        self.v
    }
}
impl fmt::Debug for Value { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("Value(..)") } }
#[cfg(not(limonite))]
impl Trace for Value {
    fn trace(&self, t: &mut gcmodule::Tracer) { imp_value::trace(&self.v, t) }
    fn is_type_tracked() -> bool { true }
}
#[cfg(not(limonite))]
impl Trace for Undefined { fn is_type_tracked() -> bool { false } }
#[cfg(not(limonite))]
impl Trace for Null { fn is_type_tracked() -> bool { false } }
#[cfg(not(limonite))]
impl Trace for FnValue {
    fn trace(&self, t: &mut gcmodule::Tracer) { self.0.trace(t) }
    fn is_type_tracked() -> bool { true }
}

#[cfg(not(limonite))]
mod imp_value {
    //! A value is a box shared by its clones (its identity, `same`). A type the collector need not see (numbers,
    //! strings: `is_type_tracked` false) is in an `Rc`. Any other type is in a `Cc`: one node of the collector's graph
    //! however many clones share it, so each holder of a clone traces one edge to it, and the node traces the value.
    //! (Tracing through an `Rc` shared by several holders would count the value's own edges once per holder.)
    //!
    //! A `Value::keyed` of a handle no bigger than a pointer (`Obj`, `Object`, `Symbol`) is the handle itself, with
    //! no box (`Handle`): each clone of the value is a clone of the handle, owning its own count, so tracing it from
    //! its holder is exactly tracing a field of that type. Its identity is the object's (its key).
    use crate::collections::{Key, KeyId};
    use crate::gc::Gc as Cc;
    use gcmodule::{Trace, Tracer};
    use std::any::Any;
    use std::rc::Rc;
    /// the value and, for `Value::keyed`, how a `Map`/`Set` keys it
    pub struct Boxed<T> { v: T, key: Option<fn(&T) -> KeyId> }
    pub trait Held {
        fn any(&self) -> &dyn Any;
        fn key(&self) -> Option<KeyId>;
    }
    impl<T: Any> Held for Boxed<T> {
        fn any(&self) -> &dyn Any { &self.v }
        fn key(&self) -> Option<KeyId> { self.key.map(|k| k(&self.v)) }
    }
    impl<T: Trace> Trace for Boxed<T> {
        fn trace(&self, t: &mut Tracer) { self.v.trace(t) }
        fn is_type_tracked() -> bool { T::is_type_tracked() }
    }
    pub trait TracedHeld: Held + Trace {}
    impl<T: Held + Trace> TracedHeld for T {}
    pub struct Node(Box<dyn TracedHeld>);
    impl Trace for Node {
        fn trace(&self, t: &mut Tracer) { self.0.trace(t) }
        fn is_type_tracked() -> bool { true }
    }
    /// a handle stored in place: `bits` holds a `T` (written and read only by `VtOf::<T>`'s functions)
    pub struct Handle { bits: Bits, vt: &'static HandleVt }
    type Bits = core::mem::MaybeUninit<usize>;
    pub struct HandleVt {
        clone: unsafe fn(&Bits) -> Bits,
        drop: unsafe fn(&mut Bits),
        trace: unsafe fn(&Bits, &mut Tracer),
        any: unsafe fn(&Bits) -> &dyn Any,
        key: unsafe fn(&Bits) -> KeyId,
    }
    struct VtOf<T>(core::marker::PhantomData<T>);
    impl<T: Key> VtOf<T> {
        const VT: HandleVt = HandleVt { clone: Self::clone, drop: Self::drop, trace: Self::trace, any: Self::any, key: Self::key };
        /// (safety, for each: `b` holds a `T`, see `handle`)
        unsafe fn at(b: &Bits) -> &T { unsafe { &*(b.as_ptr() as *const T) } }
        unsafe fn clone(b: &Bits) -> Bits { let mut n = Bits::uninit(); unsafe { (n.as_mut_ptr() as *mut T).write(Self::at(b).clone()) }; n }
        unsafe fn drop(b: &mut Bits) { unsafe { core::ptr::drop_in_place(b.as_mut_ptr() as *mut T) } }
        unsafe fn trace(b: &Bits, t: &mut Tracer) { unsafe { Self::at(b) }.trace(t) }
        unsafe fn any(b: &Bits) -> &dyn Any { unsafe { Self::at(b) } }
        unsafe fn key(b: &Bits) -> KeyId { unsafe { Self::at(b) }.key() }
    }
    impl Clone for Handle { fn clone(&self) -> Self { Handle { bits: unsafe { (self.vt.clone)(&self.bits) }, vt: self.vt } } }
    impl Drop for Handle { fn drop(&mut self) { unsafe { (self.vt.drop)(&mut self.bits) } } }
    impl Handle {
        fn any(&self) -> &dyn Any { unsafe { (self.vt.any)(&self.bits) } }
        fn key(&self) -> KeyId { unsafe { (self.vt.key)(&self.bits) } }
    }

    #[derive(Clone)]
    pub enum Inner { Plain(Rc<dyn Any>), Keyed(Rc<dyn Held>), Traced(Cc<Node>), Handle(Handle) }
    fn any(i: &Inner) -> &dyn Any { match i { Inner::Plain(r) => &**r, Inner::Keyed(r) => r.any(), Inner::Traced(c) => c.0.any(), Inner::Handle(h) => h.any() } }
    pub fn new<T: Trace>(v: T) -> Inner { keyed(v, None) }
    pub fn untraced<T: 'static>(v: T) -> Inner { Inner::Plain(Rc::new(v)) }
    pub fn keyed<T: Trace>(v: T, key: Option<fn(&T) -> KeyId>) -> Inner {
        if T::is_type_tracked() { Inner::Traced(Cc::new(Node(Box::new(Boxed { v, key })))) }
        else if key.is_some() { Inner::Keyed(Rc::new(Boxed { v, key })) }
        else { Inner::Plain(Rc::new(v)) }
    }
    /// `Value::keyed`: a handle that fits in place is stored there, anything else boxed
    pub fn handle<T: Key>(v: T) -> Inner {
        if core::mem::size_of::<T>() <= core::mem::size_of::<Bits>() && core::mem::align_of::<T>() <= core::mem::align_of::<Bits>() {
            let mut bits = Bits::uninit();
            // (fits, as just checked; read back only as a `T`, by `VtOf::<T>`)
            unsafe { (bits.as_mut_ptr() as *mut T).write(v) };
            Inner::Handle(Handle { bits, vt: &VtOf::<T>::VT })
        } else {
            keyed(v, Some(<T as Key>::key))
        }
    }
    pub fn get<T: Clone + 'static>(i: &Inner) -> T {
        match any(i).downcast_ref::<T>() { Some(v) => v.clone(), None => panic!("port::Value holds another type than {}", core::any::type_name::<T>()) }
    }
    pub fn same(a: &Inner, b: &Inner) -> bool {
        match (a, b) {
            (Inner::Handle(x), Inner::Handle(y)) => x.any().type_id() == y.any().type_id() && x.key() == y.key(),
            _ => addr(a) == addr(b),
        }
    }
    pub fn addr(a: &Inner) -> usize {
        match a {
            Inner::Plain(r) => Rc::as_ptr(r) as *const () as usize,
            Inner::Keyed(r) => Rc::as_ptr(r) as *const () as usize,
            Inner::Traced(c) => &**c as *const Node as usize,
            Inner::Handle(h) => h.any() as *const dyn Any as *const () as usize,
        }
    }
    pub fn key(a: &Inner) -> Option<KeyId> { match a { Inner::Plain(_) => None, Inner::Keyed(r) => r.key(), Inner::Traced(c) => c.0.key(), Inner::Handle(h) => Some(h.key()) } }
    pub fn trace(a: &Inner, t: &mut Tracer) {
        match a { Inner::Traced(c) => c.trace(t), Inner::Handle(h) => unsafe { (h.vt.trace)(&h.bits, t) }, Inner::Plain(_) | Inner::Keyed(_) => {} }
    }
    pub fn undefined() -> Inner { new(super::Undefined) }
    pub fn null() -> Inner { new(super::Null) }
    pub fn function(f: super::Func<dyn Fn(&super::Value, &[super::Value]) -> Result<super::Value, crate::thrown::Thrown>>) -> super::Value {
        // keyed by the function, as JS keys a function
        super::Value { v: keyed(super::FnValue(f), Some(|f| KeyId::Addr(f.0.addr()))), ty: core::any::TypeId::of::<super::FnValue>(), eq: Some(|a, b| a.get::<super::FnValue>() == b.get::<super::FnValue>()) }
    }
    pub fn is_function(v: &super::Value) -> bool { v.is::<super::FnValue>() }
    pub fn call(v: &super::Value, this: &super::Value, args: &[super::Value]) -> Result<super::Value, crate::thrown::Thrown> {
        if !v.is::<super::FnValue>() { return Err(crate::thrown::Thrown::new(crate::thrown::TypeError("not a function".into()))) }
        (v.get::<super::FnValue>().0)(this, args)
    }
}
#[cfg(limonite)]
mod imp_value {
    use crate::js::{cloned, wrap, Js};
    pub type Inner = Js;
    pub fn new<T: 'static>(v: T) -> Inner { wrap(v) }
    pub fn untraced<T: 'static>(v: T) -> Inner { wrap(v) }
    pub fn get<T: Clone + 'static>(i: &Inner) -> T { cloned::<T>(*i) }
    pub fn undefined() -> Inner {
        #[allow(improper_ctypes)]
        unsafe extern "C" { #[link_name = "js:= undefined"] fn undef() -> Js; }
        unsafe { undef() }
    }
    pub fn null() -> Inner {
        #[allow(improper_ctypes)]
        unsafe extern "C" { #[link_name = "js:= null"] fn null_() -> Js; }
        unsafe { null_() }
    }
    #[allow(improper_ctypes)]
    unsafe extern "C" {
        // (the throw boxes' set comes in as $1, looked up once)
        #[link_name = "js:= ((f, s) => function (...a) { const r = f([this, ...a]); if (s.has(r)) throw r[\"@port/throw\"]; return r; })($0, $1)"]
        fn make_fn(f: Js, throw_boxes: Js) -> Js;
        #[link_name = "js:= typeof $0 === \"function\""] fn is_fn(v: Js) -> bool;
        #[link_name = "js:= $0(Reflect.apply, $1, $2, $3)"] fn apply_in(t: Js, f: Js, this: Js, args: Js) -> Js;
        #[link_name = "js:= $0[\"@port/throw\"]"] fn thrown(r: Js) -> Js;
        #[link_name = "js:= $0.length"] fn len(a: Js) -> usize;
        #[link_name = "js:= $0[$1]"] fn at(a: Js, i: usize) -> Js;
        #[link_name = "js:= []"] fn arr() -> Js;
        #[link_name = "js:= ($0.push($1), undefined)"] fn push(a: Js, v: Js);
    }
    pub fn function(f: super::Func<dyn Fn(&super::Value, &[super::Value]) -> Result<super::Value, crate::thrown::Thrown>>) -> super::Value {
        use crate::js::{closure1, value_from_js, value_to_js, thrown_to_js};
        let g = closure1(move |a: Js| -> Js {
            let n = unsafe { len(a) };
            let this = value_from_js(unsafe { at(a, 0) });
            let args: Vec<super::Value> = (1..n).map(|i| value_from_js(unsafe { at(a, i) })).collect();
            match f(&this, &args) { Ok(v) => value_to_js(&v), Err(e) => unsafe { crate::js::throw_box(thrown_to_js(e)) } }
        });
        super::Value::with_eq(crate::js::JsAny(unsafe { make_fn(g, crate::js::throw_boxes()) }))
    }
    pub fn is_function(v: &super::Value) -> bool { v.is::<crate::js::JsAny>() && unsafe { is_fn(v.get::<crate::js::JsAny>().0) } }
    pub fn call(v: &super::Value, this: &super::Value, args: &[super::Value]) -> Result<super::Value, crate::thrown::Thrown> {
        use crate::js::{thrown_from_js, value_from_js, value_to_js};
        let a = unsafe { arr() };
        for x in args { unsafe { push(a, value_to_js(x)) } }
        let r = unsafe { apply_in(crate::js::try3(), value_to_js(v), value_to_js(this), a) };
        if unsafe { crate::js::threw(r) } { Err(thrown_from_js(unsafe { thrown(r) })) } else { Ok(value_from_js(r)) }
    }
    pub fn addr(_: &Inner) -> usize { 0 }
    pub fn same(a: &Inner, b: &Inner) -> bool {
        #[allow(improper_ctypes)]
        unsafe extern "C" { #[link_name = "js:= $0 === $1"] fn eq(a: Js, b: Js) -> bool; }
        unsafe { eq(*a, *b) }
    }
}

// ---- Func

/// A JS function: a shared Rust closure (`Func<dyn Fn(A) -> B>`).
///
/// Natively a closure's captures are invisible to the collector: one made with [`Func::from_rc`] is not traced, so a
/// cycle through what it captured is not freed (a leak). [`Func::traced`] declares the captures instead: they are
/// owned by the function's own node in the collector's graph (a `Cc`, shared by the clones), which traces them, and
/// the body is a plain `fn` that is given them, so it cannot hold anything the node does not trace. On the web both
/// are a plain closure.
pub struct Func<F: ?Sized + 'static>(imp_func::Inner<F>);
impl<F: ?Sized> Func<F> {
    pub fn from_rc(f: std::rc::Rc<F>) -> Func<F> { Func(imp_func::plain(f)) }
    /// A function whose captures the collector sees: `captures` (anything `Trace`: an `Obj`, a tuple of handles), and
    /// `body`, a `Copy` closure or `fn` (owning nothing) called with them then the arguments:
    /// `Func::traced(host.clone(), |host, a, b| equals(host, a, b))` for a `Func<dyn Fn(&Value, &Value) -> R>`.
    /// Signatures: up to three arguments by reference, or `Value`s by value (see [`TracedSig`]).
    pub fn traced<C: Trace, G>(captures: C, body: G) -> Func<F> where F: TracedSig<C, G> { Func(imp_func::traced(captures, body)) }
    /// the same function (JS's `===`)
    pub fn same(&self, other: &Func<F>) -> bool { self.addr() == other.addr() }
    /// identity as a number, for keys
    pub fn addr(&self) -> usize { imp_func::addr(&self.0) }
}
impl<F: ?Sized> Clone for Func<F> { fn clone(&self) -> Self { Func(self.0.clone()) } }
impl<F: ?Sized> core::ops::Deref for Func<F> { type Target = F; fn deref(&self) -> &F { imp_func::get(&self.0) } }
#[cfg(not(limonite))]
impl<F: ?Sized> Trace for Func<F> {
    fn trace(&self, t: &mut gcmodule::Tracer) { imp_func::trace(&self.0, t) }
    fn is_type_tracked() -> bool { true }
}

/// A `dyn Fn(..)` signature [`Func::traced`] can make from captures `C` and a body `G`, called with the captures
/// first. The body is `Copy`: a `Copy` value has no destructor, so it owns no reference count the collector would have
/// to see (a plain `fn`, or a closure capturing nothing, is `Copy`).
pub trait TracedSig<C: Trace, G>: 'static {
    /// (natively) the closure, reading the captures through `captures`, a pointer into the node that owns them,
    /// which every holder of the closure holds (so valid whenever it runs)
    #[doc(hidden)]
    #[cfg(not(limonite))]
    fn bind(captures: *const C, body: G) -> std::rc::Rc<Self>;
    #[doc(hidden)]
    #[cfg(limonite)]
    fn bind(captures: C, body: G) -> std::rc::Rc<Self>;
}
macro_rules! traced_sigs {
    ($( [$($g:tt)*] ($($a:ident: $t:ty),*); )*) => { $(
        impl<C: Trace, R: 'static, G: Fn(&C, $($t),*) -> R + Copy + 'static, $($g)*> TracedSig<C, G> for dyn Fn($($t),*) -> R {
            #[cfg(not(limonite))]
            fn bind(captures: *const C, body: G) -> std::rc::Rc<Self> {
                // (safety: see `imp_func::traced`: every holder of this closure holds the node owning the captures)
                std::rc::Rc::new(move |$($a: $t),*| body(unsafe { &*captures }, $($a),*))
            }
            #[cfg(limonite)]
            fn bind(captures: C, body: G) -> std::rc::Rc<Self> { std::rc::Rc::new(move |$($a: $t),*| body(&captures, $($a),*)) }
        }
    )* } }
// Arguments by reference are generic; by value they are named types (a generic `A` by value would also match `&A`,
// which coherence only warns about today): add a shape here when a caller needs it.
traced_sigs! {
    [] ();
    [A: ?Sized + 'static] (a: &A);
    [A: ?Sized + 'static, B: ?Sized + 'static] (a: &A, b: &B);
    [A: ?Sized + 'static, B: ?Sized + 'static, D: ?Sized + 'static] (a: &A, b: &B, d: &D);
    [] (a: Value);
    [] (a: Option<Value>);
    [] (a: Value, b: Value);
    [] (a: u32);
    [] (a: f64);
    [] (a: bool);
    [A: ?Sized + 'static] (a: &A, b: Value);
}

#[cfg(not(limonite))]
mod imp_func {
    use super::TracedSig;
    use crate::gc::Gc as Cc;
    use gcmodule::{Trace, Tracer};
    use std::rc::Rc;
    /// The closure, and for a traced one the node owning what it captured. The closure of a traced function is
    /// held only by `Inner`s, each holding the node too, so the node outlives every call; it reads the captures
    /// through a pointer into the node's box. (The closure is dropped first.)
    pub struct Inner<F: ?Sized + 'static> { f: Rc<F>, captures: Option<Cc<Captures>> }
    impl<F: ?Sized> Clone for Inner<F> { fn clone(&self) -> Self { Inner { f: self.f.clone(), captures: self.captures.clone() } } }
    pub struct Captures(Box<dyn Trace>);
    impl Trace for Captures {
        fn trace(&self, t: &mut Tracer) { self.0.trace(t) }
        fn is_type_tracked() -> bool { true }
    }
    pub fn plain<F: ?Sized>(f: Rc<F>) -> Inner<F> { Inner { f, captures: None } }
    pub fn traced<C: Trace, G, F: ?Sized + TracedSig<C, G>>(captures: C, body: G) -> Inner<F> {
        let captures = Box::new(captures);
        // The closure reads the captures through this pointer: they stay in this box, owned by the node every holder
        // of the closure holds, never moved or dropped before it; and the body (`Copy`: it owns nothing) only borrows
        // them for a call.
        let p: *const C = &*captures;
        Inner { f: F::bind(p, body), captures: Some(Cc::new(Captures(captures))) }
    }
    pub fn get<F: ?Sized>(i: &Inner<F>) -> &F { &i.f }
    pub fn addr<F: ?Sized>(i: &Inner<F>) -> usize { Rc::as_ptr(&i.f) as *const () as usize }
    pub fn trace<F: ?Sized>(i: &Inner<F>, t: &mut Tracer) { if let Some(c) = &i.captures { c.trace(t) } }
}
#[cfg(limonite)]
mod imp_func {
    use super::{Trace, TracedSig};
    use std::rc::Rc;
    pub type Inner<F> = Rc<F>;
    pub fn plain<F: ?Sized>(f: Rc<F>) -> Inner<F> { f }
    pub fn traced<C: Trace, G, F: ?Sized + TracedSig<C, G>>(captures: C, body: G) -> Inner<F> { F::bind(captures, body) }
    pub fn get<F: ?Sized>(i: &Inner<F>) -> &F { i }
    pub fn addr<F: ?Sized>(i: &Inner<F>) -> usize { Rc::as_ptr(i) as *const () as usize }
}

// ---- MaybeStr

/// `string | undefined`, as a field JS code reads directly: on the web the JS string itself (or `undefined`);
/// natively an `Option<Rc<str>>`.
#[derive(Clone, Default)]
pub struct MaybeStr(imp_str::Inner);
impl MaybeStr {
    pub fn none() -> MaybeStr { MaybeStr(imp_str::none()) }
    pub fn of(s: &str) -> MaybeStr { MaybeStr(imp_str::of(s)) }
    pub fn from_option(s: Option<String>) -> MaybeStr { match s { Some(s) => MaybeStr::of(&s), None => MaybeStr::none() } }
    pub fn to_option(&self) -> Option<String> { imp_str::get(&self.0) }
    pub fn is_some(&self) -> bool { imp_str::is_some(&self.0) }
}
impl fmt::Debug for MaybeStr { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(&self.to_option(), f) } }
#[cfg(not(limonite))]
impl Trace for MaybeStr { fn is_type_tracked() -> bool { false } }
#[cfg(not(limonite))]
mod imp_str {
    use std::rc::Rc;
    pub type Inner = Option<Rc<str>>;
    pub fn none() -> Inner { None }
    pub fn of(s: &str) -> Inner { Some(Rc::from(s)) }
    pub fn get(i: &Inner) -> Option<String> { i.as_ref().map(|s| s.to_string()) }
    pub fn is_some(i: &Inner) -> bool { i.is_some() }
}
#[cfg(limonite)]
mod imp_str {
    #![allow(improper_ctypes)]
    use crate::js::{string, text, Js};
    #[derive(Clone, Copy)]
    pub struct Inner(Js);
    impl Default for Inner { fn default() -> Self { none() } }
    unsafe extern "C" {
        #[link_name = "js:= undefined"] fn undef() -> Js;
        #[link_name = "js:= $0 !== undefined"] fn defined(v: Js) -> bool;
    }
    pub fn none() -> Inner { Inner(unsafe { undef() }) }
    pub fn of(s: &str) -> Inner { Inner(text(s)) }
    pub fn get(i: &Inner) -> Option<String> { if unsafe { defined(i.0) } { Some(string(i.0)) } else { None } }
    pub fn is_some(i: &Inner) -> bool { unsafe { defined(i.0) } }
}
