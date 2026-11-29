//! JS objects with JS's object model: [`Object`] (plain objects, arrays, prototypes), [`PropertyKey`] (a string or a
//! [`Symbol`]), [`Descriptor`], and [`Proxy`] with a [`ProxyHandler`]'s traps.
//!
//! On the web each is the JS thing itself and every operation is `Reflect`'s. Natively, an `Object` is plain data:
//! own properties in JS's order (integer keys ascending, then strings, then symbols, each in insertion order), a
//! prototype chain, arrays with a live `length`, getter and setter properties (called with the receiver as `this`,
//! through the prototype chain as JS does). Not yet natively (each fails at once with a message): non-writable or
//! non-configurable properties other than an array's `length`, frozen objects. A native `Proxy` is an object whose
//! every operation goes to its handler.
//!
//! An operation can throw (a getter, a proxy trap), so each returns `Result<_, Thrown>`.
#[cfg_attr(limonite, allow(unused_imports))] // (`Trace` impls are native only)
use crate::obj::{Trace, Value};
use crate::thrown::{Thrown, TypeError};
use core::fmt;

type R<T> = Result<T, Thrown>;

/// A property's descriptor (`Object.getOwnPropertyDescriptor`); a field left out is `None`
#[derive(Clone, Default, Debug)]
pub struct Descriptor {
    pub value: Option<Value>,
    pub get: Option<Value>,
    pub set: Option<Value>,
    pub writable: Option<bool>,
    pub enumerable: Option<bool>,
    pub configurable: Option<bool>,
}
#[cfg(not(limonite))]
impl Trace for Descriptor {
    fn trace(&self, t: &mut gcmodule::Tracer) { self.value.trace(t); self.get.trace(t); self.set.trace(t) }
    fn is_type_tracked() -> bool { true }
}
impl Descriptor {
    /// `{ value, writable: true, enumerable: true, configurable: true }`
    pub fn data(value: Value) -> Descriptor { Descriptor { value: Some(value), writable: Some(true), enumerable: Some(true), configurable: Some(true), ..Default::default() } }
    pub fn is_accessor(&self) -> bool { self.get.is_some() || self.set.is_some() }
}

/// A proxy handler: each trap defaults to what `Reflect` does, so a handler writes only the traps it changes.
pub trait ProxyHandler: 'static {
    fn get(&self, target: &Object, key: &PropertyKey, receiver: &Value) -> R<Value> { target.get_with(key, receiver) }
    fn set(&self, target: &Object, key: &PropertyKey, value: Value, receiver: &Value) -> R<bool> { target.set_with(key, value, receiver) }
    fn has(&self, target: &Object, key: &PropertyKey) -> R<bool> { target.has(key) }
    fn delete_property(&self, target: &Object, key: &PropertyKey) -> R<bool> { target.delete(key) }
    fn own_keys(&self, target: &Object) -> R<Vec<PropertyKey>> { target.own_keys() }
    fn get_own_property_descriptor(&self, target: &Object, key: &PropertyKey) -> R<Option<Descriptor>> { target.get_own_property_descriptor(key) }
    fn define_property(&self, target: &Object, key: &PropertyKey, desc: Descriptor) -> R<bool> { target.define_property(key, desc) }
    fn get_prototype_of(&self, target: &Object) -> R<Option<Object>> { target.get_prototype_of() }
    fn set_prototype_of(&self, target: &Object, proto: Option<Object>) -> R<bool> { target.set_prototype_of(proto) }
    fn prevent_extensions(&self, target: &Object) -> R<bool> { target.prevent_extensions() }
    /// (natively) the objects the handler holds, for the cycle collector: a handler holding the data its proxy
    /// wraps forms a cycle the collector must see
    #[cfg(not(limonite))]
    fn trace(&self, _t: &mut gcmodule::Tracer) {}
}

pub use imp::{Object, PropertyKey, Symbol};

/// `new Proxy(target, handler)`
pub struct Proxy;
impl Proxy {
    pub fn new(target: &Object, handler: std::rc::Rc<dyn ProxyHandler>) -> Object { imp::proxy(target, handler) }
}

impl Object {
    /// `Reflect.get(o, key)` (the object itself as the receiver)
    pub fn get(&self, key: &PropertyKey) -> R<Value> { self.get_with(key, &self.to_value()) }
    /// `Reflect.set(o, key, v)`
    pub fn set(&self, key: &PropertyKey, value: Value) -> R<bool> { self.set_with(key, value, &self.to_value()) }
    /// `Object.keys(o)`: own enumerable string keys
    pub fn keys(&self) -> R<Vec<PropertyKey>> {
        let mut out = vec![];
        for k in self.own_keys()? { if k.is_symbol() { continue } if self.get_own_property_descriptor(&k)?.is_some_and(|d| d.enumerable != Some(false)) { out.push(k) } }
        Ok(out)
    }
    /// `Object.prototype.hasOwnProperty.call(o, key)`
    pub fn has_own(&self, key: &PropertyKey) -> R<bool> { Ok(self.get_own_property_descriptor(key)?.is_some()) }
    /// the object as a `Value` (compared by identity, as JS compares objects)
    pub fn to_value(&self) -> Value { Value::keyed(self.clone()) }
    /// the object a `Value` holds: an `Object`, or (on the web) a JS object or function that came from JS
    pub fn from_value(v: &Value) -> Option<Object> { imp::from_value(v) }
    /// `globalThis` (on the web); natively there is no host global object: `None`
    pub fn global_this() -> Option<Object> { imp::global_this() }
}
impl PartialEq for Object { fn eq(&self, other: &Object) -> bool { self.same(other) } }
impl fmt::Debug for Object { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "Object({})", if self.is_array() { "array" } else { "object" }) } }
/// JS's `===` on keys: strings by text, symbols by identity (on the web a symbol's `Key` id does not tell symbols apart)
impl PartialEq for PropertyKey {
    fn eq(&self, other: &PropertyKey) -> bool {
        match (self.symbol(), other.symbol()) { (Some(a), Some(b)) => a.same(&b), (None, None) => self.as_str() == other.as_str(), _ => false }
    }
}
impl fmt::Debug for PropertyKey { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match self.as_str() { Some(s) => write!(f, "{s:?}"), None => write!(f, "Symbol({})", self.symbol().and_then(|s| s.description()).unwrap_or_default()) } } }
impl PartialEq for Symbol { fn eq(&self, other: &Symbol) -> bool { self.same(other) } }
impl fmt::Debug for Symbol { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "Symbol({})", self.description().unwrap_or_default()) } }
impl From<&str> for PropertyKey { fn from(s: &str) -> PropertyKey { PropertyKey::str(s) } }
impl From<Symbol> for PropertyKey { fn from(s: Symbol) -> PropertyKey { PropertyKey::sym(&s) } }

#[cfg_attr(limonite, allow(dead_code))]
fn unsupported(what: &str) -> Thrown { Thrown::new(TypeError(format!("port: native objects do not support {what} yet (plain data properties only)"))) }

/// an array index: the canonical decimal form of 0..2^32-2
fn array_index(s: &str) -> Option<u32> {
    let n: u32 = s.parse().ok()?;
    if n == u32::MAX || n.to_string() != s { return None }
    Some(n)
}

#[cfg(not(limonite))]
mod imp {
    use super::*;
    use crate::collections::{Ephemerons, Key, KeyId};
    use crate::obj::{Obj, Slot};
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::rc::Rc;

    // ---- Symbol and PropertyKey
    struct SymData { description: Option<String> }
    /// A JS symbol: unique, with a description
    #[derive(Clone)]
    pub struct Symbol(Rc<SymData>);
    impl Symbol {
        /// `Symbol(description)`
        pub fn new(description: Option<&str>) -> Symbol { Symbol(Rc::new(SymData { description: description.map(String::from) })) }
        pub fn description(&self) -> Option<String> { self.0.description.clone() }
        pub fn same(&self, o: &Symbol) -> bool { Rc::ptr_eq(&self.0, &o.0) }
    }
    impl Trace for Symbol { fn is_type_tracked() -> bool { false } }
    impl Key for Symbol { fn key(&self) -> KeyId { KeyId::Addr(Rc::as_ptr(&self.0) as *const () as usize) } }

    #[derive(Clone)]
    enum K { Str(Rc<str>), Sym(Symbol) }
    /// A property key: a string or a symbol
    #[derive(Clone)]
    pub struct PropertyKey(K);
    impl PropertyKey {
        pub fn str(s: &str) -> PropertyKey { PropertyKey(K::Str(Rc::from(s))) }
        pub fn sym(s: &Symbol) -> PropertyKey { PropertyKey(K::Sym(s.clone())) }
        pub fn index(i: u32) -> PropertyKey { PropertyKey::str(&i.to_string()) }
        pub fn is_symbol(&self) -> bool { matches!(self.0, K::Sym(_)) }
        pub fn as_str(&self) -> Option<String> { match &self.0 { K::Str(s) => Some(s.to_string()), K::Sym(_) => None } }
        pub fn symbol(&self) -> Option<Symbol> { match &self.0 { K::Sym(s) => Some(s.clone()), K::Str(_) => None } }
        /// the array index it names, if any
        pub fn as_index(&self) -> Option<u32> { match &self.0 { K::Str(s) => array_index(s), K::Sym(_) => None } }
        /// `typeof key === "string"` as a `Value` / a symbol as a `Value`
        pub fn to_value(&self) -> Value { match &self.0 { K::Str(s) => Value::with_eq(s.to_string()), K::Sym(s) => Value::keyed(s.clone()) } }
        pub fn from_value(v: &Value) -> Option<PropertyKey> {
            if v.is::<String>() { return Some(PropertyKey::str(&v.get::<String>())) }
            if v.is::<Symbol>() { return Some(PropertyKey::sym(&v.get::<Symbol>())) }
            let n = v.to_number();
            if n.fract() == 0.0 && n >= 0.0 && n < u32::MAX as f64 { return Some(PropertyKey::index(n as u32)) }
            None
        }
    }
    impl Trace for PropertyKey { fn is_type_tracked() -> bool { false } }
    impl Key for PropertyKey {
        fn key(&self) -> KeyId { match &self.0 { K::Str(s) => KeyId::Text(s.to_string()), K::Sym(s) => s.key() } }
    }

    // ---- objects
    /// a data property's value, or an accessor's getter and setter (either may be missing)
    #[derive(Clone)]
    enum Slotted { Data(Value), Accessor(Option<Value>, Option<Value>) }
    #[derive(Clone)]
    struct Prop { value: Slotted, enumerable: bool }
    impl Prop {
        fn data(value: Value, enumerable: bool) -> Prop { Prop { value: Slotted::Data(value), enumerable } }
        fn descriptor(&self) -> Descriptor {
            match &self.value {
                Slotted::Data(v) => Descriptor { value: Some(v.clone()), writable: Some(true), enumerable: Some(self.enumerable), configurable: Some(true), ..Default::default() },
                Slotted::Accessor(g, st) => Descriptor { get: Some(g.clone().unwrap_or_default()), set: Some(st.clone().unwrap_or_default()), enumerable: Some(self.enumerable), configurable: Some(true), ..Default::default() },
            }
        }
    }
    #[derive(Default)]
    struct Props { entries: Vec<Option<(PropertyKey, Prop)>>, index: HashMap<KeyId, usize>, live: usize }
    impl Props {
        fn get(&self, k: &PropertyKey) -> Option<&Prop> { self.index.get(&k.key()).and_then(|&i| self.entries[i].as_ref().map(|e| &e.1)) }
        fn put(&mut self, k: PropertyKey, p: Prop) {
            let id = k.key();
            match self.index.get(&id) { Some(&i) => self.entries[i] = Some((k, p)), None => { self.index.insert(id, self.entries.len()); self.entries.push(Some((k, p))); self.live += 1 } }
        }
        fn remove(&mut self, k: &PropertyKey) -> bool {
            match self.index.remove(&k.key()) {
                Some(i) => { self.entries[i] = None; self.live -= 1; if self.live * 2 < self.entries.len() && self.entries.len() > 16 { self.compact() } true }
                None => false,
            }
        }
        fn compact(&mut self) {
            self.entries.retain(|e| e.is_some());
            self.index.clear();
            for (i, e) in self.entries.iter().enumerate() { self.index.insert(e.as_ref().unwrap().0.key(), i); }
        }
    }
    struct Proxied { target: Object, handler: Rc<dyn ProxyHandler> }
    struct ObjData { array: bool, proto: Slot<Option<Object>>, props: Slot<Props>, len: Cell<u32>, extensible: Cell<bool>, proxy: Option<Proxied>, weak: Ephemerons }
    impl Trace for ObjData {
        fn trace(&self, t: &mut gcmodule::Tracer) {
            self.proto.trace(t);
            self.props.with(|ps| for (_, p) in ps.entries.iter().flatten() { match &p.value { Slotted::Data(v) => v.trace(t), Slotted::Accessor(g, st) => { g.trace(t); st.trace(t) } } });
            self.weak.trace(t);
            if let Some(p) = &self.proxy {
                p.target.trace(t);
                // The handler is an `Rc`: traced only while this proxy is its one holder. Shared (another proxy, or
                // the caller, kept a clone), its edges would be counted once per holder, and the collector could
                // free what a holder it cannot see still reaches; untraced, a cycle through it is a leak instead.
                if Rc::strong_count(&p.handler) == 1 && Rc::weak_count(&p.handler) == 0 { p.handler.trace(t) }
            }
        }
        fn is_type_tracked() -> bool { true }
    }
    /// A JS object (a handle: clones are the same object)
    #[derive(Clone)]
    pub struct Object(Obj<ObjData>);
    impl Trace for Object { fn trace(&self, t: &mut gcmodule::Tracer) { self.0.trace(t) } fn is_type_tracked() -> bool { true } }
    impl Key for Object {
        fn key(&self) -> KeyId { KeyId::Addr(self.0.addr()) }
        /// a `WeakMap`'s entry for an object lives in the object (an ephemeron)
        fn ephemerons(&self) -> Option<&Ephemerons> { Some(&self.0.weak) }
    }

    crate::thread_local! {
        static OBJECT_PROTO: Object = Object::make(false, None);
        static ARRAY_PROTO: Object = Object::make(false, Some(OBJECT_PROTO.with(|p| p.clone())));
    }
    impl Object {
        fn make(array: bool, proto: Option<Object>) -> Object {
            Object(Obj::new(ObjData { array, proto: Slot::new(proto), props: Slot::new(Props::default()), len: Cell::new(0), extensible: Cell::new(true), proxy: None, weak: Ephemerons::default() }))
        }
        fn props<T>(&self, f: impl FnOnce(&mut Props) -> T) -> T { let mut p = self.0.props.take(); let r = f(&mut p); self.0.props.set(p); r }
        /// `{}`
        pub fn new() -> Object { Object::make(false, Some(Object::object_prototype())) }
        /// `[]`
        pub fn new_array() -> Object { Object::make(true, Some(Object::array_prototype())) }
        /// `Object.create(proto)`; `Object.create(null)` is `None`
        pub fn create(proto: Option<&Object>) -> Object { Object::make(false, proto.cloned()) }
        /// `Object.prototype`, `Array.prototype` (natively empty: no built-in methods)
        pub fn object_prototype() -> Object { OBJECT_PROTO.with(|p| p.clone()) }
        pub fn array_prototype() -> Object { ARRAY_PROTO.with(|p| p.clone()) }
        pub fn same(&self, o: &Object) -> bool { self.0.same(&o.0) }
        /// `Array.isArray(o)` (a proxy answers for its target)
        pub fn is_array(&self) -> bool { match &self.0.proxy { Some(p) => p.target.is_array(), None => self.0.array } }
        /// whether it is a proxy
        pub fn is_proxy(&self) -> bool { self.0.proxy.is_some() }

        pub fn get_with(&self, key: &PropertyKey, receiver: &Value) -> R<Value> {
            if let Some(p) = &self.0.proxy { return p.handler.get(&p.target, key, receiver) }
            if self.0.array && key.as_str().as_deref() == Some("length") { return Ok(Value::with_eq(self.0.len.get() as f64)) }
            match self.0.props.with(|ps| ps.get(key).map(|p| p.value.clone())) {
                Some(Slotted::Data(v)) => return Ok(v),
                // (a getter, called with the receiver as `this`; none: undefined)
                Some(Slotted::Accessor(g, _)) => return match g { Some(g) if !g.is_undefined() => g.call(receiver, &[]), _ => Ok(Value::undefined()) },
                None => {}
            }
            match self.0.proto.get() { Some(proto) => proto.get_with(key, receiver), None => Ok(Value::undefined()) }
        }
        /// The accessor `key` names on this object or its prototypes (JS's OrdinarySet looks along the chain for a
        /// setter), stopping at a data property or a proxy
        fn accessor_on_chain(&self, key: &PropertyKey) -> Option<Option<Value>> {
            let mut o = Some(self.clone());
            while let Some(x) = o {
                if x.0.proxy.is_some() { return None }
                match x.0.props.with(|ps| ps.get(key).map(|p| p.value.clone())) {
                    Some(Slotted::Accessor(_, st)) => return Some(st),
                    Some(Slotted::Data(_)) => return None,
                    None => o = x.0.proto.get(),
                }
            }
            None
        }
        pub fn set_with(&self, key: &PropertyKey, value: Value, receiver: &Value) -> R<bool> {
            if let Some(p) = &self.0.proxy { return p.handler.set(&p.target, key, value, receiver) }
            // (a setter here or on a prototype is called with the receiver as `this`; an accessor without one ignores
            // the write, false)
            if !(self.0.array && key.as_str().as_deref() == Some("length")) {
                if let Some(st) = self.accessor_on_chain(key) {
                    return match st { Some(st) if !st.is_undefined() => { st.call(receiver, &[value])?; Ok(true) } _ => Ok(false) }
                }
            }
            // (no non-writable properties natively: a set lands on the receiver, here the object itself unless it is
            // another object, as in Reflect.set)
            if let Some(r) = Object::from_value(receiver) { if !r.same(self) { return r.define_property(key, Descriptor::data(value)) } }
            if self.0.array {
                if key.as_str().as_deref() == Some("length") { return self.set_length(value) }
                if let Some(i) = key.as_index() { if i >= self.0.len.get() { self.0.len.set(i + 1) } }
            }
            let exists = self.0.props.with(|ps| ps.get(key).is_some());
            if !exists && !self.0.extensible.get() { return Ok(false) }
            let enumerable = self.0.props.with(|ps| ps.get(key).map_or(true, |p| p.enumerable));
            self.props(|ps| ps.put(key.clone(), Prop::data(value, enumerable)));
            Ok(true)
        }
        /// `ArraySetLength(A, desc)`: `length` is a writable, non-enumerable, non-configurable data property. A
        /// value that is not a length is a `RangeError` (checked first, as JS does); then a change of what cannot change
        /// (configurable, enumerable, an accessor) is refused (`false`); then the length truncates or extends.
        /// `writable: false` (freezing the length) is not supported natively and fails at once.
        fn define_length(&self, desc: Descriptor) -> R<bool> {
            let n = match &desc.value { Some(v) => Some(Self::length_of(v)?), None => None };
            if desc.configurable == Some(true) || desc.enumerable == Some(true) || desc.is_accessor() { return Ok(false) }
            if desc.writable == Some(false) { return Err(unsupported("a non-writable array length")) }
            if let Some(n) = n { self.truncate(n) }
            Ok(true)
        }
        /// `ToUint32(v)`, when it is `ToNumber(v)` (else JS's `RangeError: Invalid array length`)
        fn length_of(value: &Value) -> R<u32> {
            let n = value.to_number();
            if !(n.fract() == 0.0 && n >= 0.0 && n <= u32::MAX as f64) { return Err(Thrown::new(crate::thrown::RangeError("Invalid array length".into()))) }
            Ok(n as u32)
        }
        fn set_length(&self, value: Value) -> R<bool> {
            let n = Self::length_of(&value)?;
            self.truncate(n);
            Ok(true)
        }
        fn truncate(&self, n: u32) {
            if n < self.0.len.get() {
                let gone: Vec<PropertyKey> = self.0.props.with(|ps| ps.entries.iter().flatten().filter(|(k, _)| k.as_index().is_some_and(|i| i >= n)).map(|e| e.0.clone()).collect());
                self.props(|ps| for k in &gone { ps.remove(k); });
            }
            self.0.len.set(n);
        }
        pub fn has(&self, key: &PropertyKey) -> R<bool> {
            if let Some(p) = &self.0.proxy { return p.handler.has(&p.target, key) }
            if self.0.array && key.as_str().as_deref() == Some("length") { return Ok(true) }
            if self.0.props.with(|ps| ps.get(key).is_some()) { return Ok(true) }
            match self.0.proto.get() { Some(proto) => proto.has(key), None => Ok(false) }
        }
        pub fn delete(&self, key: &PropertyKey) -> R<bool> {
            if let Some(p) = &self.0.proxy { return p.handler.delete_property(&p.target, key) }
            if self.0.array && key.as_str().as_deref() == Some("length") { return Ok(false) }
            self.props(|ps| ps.remove(key));
            Ok(true)
        }
        /// `Reflect.ownKeys(o)`: integer keys ascending, then strings, then symbols, in insertion order
        pub fn own_keys(&self) -> R<Vec<PropertyKey>> {
            if let Some(p) = &self.0.proxy { return p.handler.own_keys(&p.target) }
            let (mut ints, mut strs, mut syms) = (vec![], vec![], vec![]);
            self.0.props.with(|ps| for (k, _) in ps.entries.iter().flatten() {
                match k.as_index() { Some(i) => ints.push((i, k.clone())), None => if k.is_symbol() { syms.push(k.clone()) } else { strs.push(k.clone()) } }
            });
            crate::num::sort_by_key(&mut ints, |e| e.0);
            let mut out: Vec<PropertyKey> = ints.into_iter().map(|e| e.1).collect();
            if self.0.array { out.push(PropertyKey::str("length")) }
            out.extend(strs);
            out.extend(syms);
            Ok(out)
        }
        pub fn get_own_property_descriptor(&self, key: &PropertyKey) -> R<Option<Descriptor>> {
            if let Some(p) = &self.0.proxy { return p.handler.get_own_property_descriptor(&p.target, key) }
            if self.0.array && key.as_str().as_deref() == Some("length") {
                return Ok(Some(Descriptor { value: Some(Value::with_eq(self.0.len.get() as f64)), writable: Some(true), enumerable: Some(false), configurable: Some(false), ..Default::default() }))
            }
            Ok(self.0.props.with(|ps| ps.get(key).map(|p| p.descriptor())))
        }
        pub fn define_property(&self, key: &PropertyKey, desc: Descriptor) -> R<bool> {
            if let Some(p) = &self.0.proxy { return p.handler.define_property(&p.target, key, desc) }
            if self.0.array && key.as_str().as_deref() == Some("length") { return self.define_length(desc) }
            if desc.configurable == Some(false) { return Err(unsupported("non-configurable properties")) }
            if desc.is_accessor() && (desc.value.is_some() || desc.writable.is_some()) { return Err(Thrown::new(TypeError("Invalid property descriptor. Cannot both specify accessors and a value or writable attribute".into()))) }
            let existing = self.0.props.with(|ps| ps.get(key).cloned());
            if existing.is_none() && !self.0.extensible.get() { return Ok(false) }
            let enumerable = desc.enumerable.unwrap_or(existing.as_ref().map_or(false, |p| p.enumerable));
            let value = if desc.is_accessor() {
                // an accessor: what the descriptor leaves out kept from an accessor already there (`undefined` is none)
                let (g0, s0) = match existing.as_ref().map(|p| &p.value) { Some(Slotted::Accessor(g, s)) => (g.clone(), s.clone()), _ => (None, None) };
                let pick = |d: Option<Value>, old: Option<Value>| match d { Some(v) if v.is_undefined() => None, Some(v) => Some(v), None => old };
                Slotted::Accessor(pick(desc.get, g0), pick(desc.set, s0))
            } else {
                // a data property; over an accessor, JS makes it non-writable unless the descriptor says writable
                let was_accessor = matches!(existing.as_ref().map(|p| &p.value), Some(Slotted::Accessor(..)));
                if desc.writable == Some(false) || (was_accessor && desc.writable != Some(true)) { return Err(unsupported("non-writable properties")) }
                let old = match existing.as_ref().map(|p| &p.value) { Some(Slotted::Data(v)) => Some(v.clone()), _ => None };
                Slotted::Data(desc.value.or(old).unwrap_or_default())
            };
            if self.0.array { if let Some(i) = key.as_index() { if i >= self.0.len.get() { self.0.len.set(i + 1) } } }
            self.props(|ps| ps.put(key.clone(), Prop { value, enumerable }));
            Ok(true)
        }
        pub fn get_prototype_of(&self) -> R<Option<Object>> {
            if let Some(p) = &self.0.proxy { return p.handler.get_prototype_of(&p.target) }
            Ok(self.0.proto.get())
        }
        pub fn set_prototype_of(&self, proto: Option<Object>) -> R<bool> {
            if let Some(p) = &self.0.proxy { return p.handler.set_prototype_of(&p.target, proto) }
            self.0.proto.set(proto);
            Ok(true)
        }
        pub fn prevent_extensions(&self) -> R<bool> {
            if let Some(p) = &self.0.proxy { return p.handler.prevent_extensions(&p.target) }
            self.0.extensible.set(false);
            Ok(true)
        }
        pub fn is_extensible(&self) -> bool { self.0.extensible.get() }
    }
    pub fn proxy(target: &Object, handler: Rc<dyn ProxyHandler>) -> Object {
        Object(Obj::new(ObjData { array: false, proto: Slot::new(None), props: Slot::new(Props::default()), len: Cell::new(0), extensible: Cell::new(true), proxy: Some(Proxied { target: target.clone(), handler }), weak: Ephemerons::default() }))
    }
    pub fn from_value(v: &Value) -> Option<Object> { if v.is::<Object>() { Some(v.get::<Object>()) } else { None } }
    pub fn global_this() -> Option<Object> { None }
}

#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use super::*;
    use crate::collections::{Key, KeyId};
    use crate::js::{closure1, cloned, thrown_from_js, thrown_to_js, value_from_js, value_to_js, wrap, Js, JsAny};
    use std::rc::Rc;

    unsafe extern "C" {
        #[link_name = "js:= Symbol($0)"] fn sym_new(d: Js) -> Js;
        #[link_name = "js:= $0.description"] fn sym_desc(s: Js) -> Js;
        #[link_name = "js:= $0 === $1"] fn eq(a: Js, b: Js) -> bool;
        #[link_name = "js:= typeof $0 === \"symbol\""] fn is_sym(k: Js) -> bool;
        #[link_name = "js:= typeof $0 === \"string\""] fn is_str(k: Js) -> bool;
        // (link texts another declaration uses with another signature are written differently: one LLVM module holding
        // both turns the call into a trap in the #[wasm] build, bin/limonite.mjs)
        #[link_name = "js:= String(($0))"] fn str_of(k: Js) -> String;
        #[link_name = "js:= $0 === undefined"] fn is_undef(v: Js) -> bool;
        #[link_name = "js:= $0 !== null && (typeof $0 === \"object\" || typeof $0 === \"function\")"] fn is_obj(v: Js) -> bool;
        #[link_name = "js:= ({})"] fn obj_new() -> Js;
        #[link_name = "js:= []"] fn arr_new() -> Js;
        #[link_name = "js:= Object.create($0)"] fn obj_create(p: Js) -> Js;
        #[link_name = "js:= null"] fn null() -> Js;
        #[link_name = "js:= $0 === null"] fn is_null(v: Js) -> bool;
        #[link_name = "js:= Object.prototype"] fn obj_proto() -> Js;
        #[link_name = "js:= Array.prototype"] fn arr_proto() -> Js;
        #[link_name = "js:= Array.isArray($0)"] fn is_arr(o: Js) -> bool;
        #[link_name = "js:= $0(Reflect.get, $1, $2, $3)"] fn r_get_in(t: Js, o: Js, k: Js, r: Js) -> Js;
        #[link_name = "js:= $0(Reflect.set, $1, $2, $3, $4)"] fn r_set_in(t: Js, o: Js, k: Js, v: Js, r: Js) -> Js;
        #[link_name = "js:= $0(Reflect.has, $1, $2)"] fn r_has_in(t: Js, o: Js, k: Js) -> Js;
        #[link_name = "js:= $0(Reflect.deleteProperty, $1, $2)"] fn r_delete_in(t: Js, o: Js, k: Js) -> Js;
        #[link_name = "js:= $0(Reflect.ownKeys, $1)"] fn r_own_keys_in(t: Js, o: Js) -> Js;
        #[link_name = "js:= $0(Reflect.getOwnPropertyDescriptor, $1, $2)"] fn r_gopd_in(t: Js, o: Js, k: Js) -> Js;
        #[link_name = "js:= $0(Reflect.defineProperty, $1, $2, $3)"] fn r_define_in(t: Js, o: Js, k: Js, d: Js) -> Js;
        #[link_name = "js:= $0(Reflect.getPrototypeOf, $1)"] fn r_proto_in(t: Js, o: Js) -> Js;
        #[link_name = "js:= $0(Reflect.setPrototypeOf, $1, $2)"] fn r_set_proto_in(t: Js, o: Js, p: Js) -> Js;
        #[link_name = "js:= $0(Reflect.preventExtensions, $1)"] fn r_prevent_in(t: Js, o: Js) -> Js;
        #[link_name = "js:= Reflect.isExtensible($0)"] fn r_is_ext(o: Js) -> bool;
        #[link_name = "js:= $0[\"@port/throw\"]"] fn thrown(r: Js) -> Js;
        #[link_name = "js:= !!$0"] fn truthy(v: Js) -> bool;
        #[link_name = "js:= $0.length"] fn len(a: Js) -> usize;
        #[link_name = "js:= $0[$1]"] fn at(a: Js, i: usize) -> Js;
        #[link_name = "js:= ($0.push($1), undefined)"] fn push(a: Js, v: Js);
        #[link_name = "js:= ((d) => { const o = {}; for (const k of [\"value\", \"get\", \"set\", \"writable\", \"enumerable\", \"configurable\"]) if (d[k] !== undefined) o[k] = d[k]; return o; })($0)"] fn desc_copy(d: Js) -> Js;
        #[link_name = "js:= ($0)[$1]"] fn prop(o: Js, k: &str) -> Js;
        #[link_name = "js:= $1 in $0"] fn has_prop(o: Js, k: &str) -> bool;
        #[link_name = "js:= (($0)[$1] = $2, undefined)"] fn put(o: Js, k: &str, v: Js);
    }
    fn res(r: Js) -> R<Js> { if unsafe { crate::js::threw(r) } { Err(thrown_from_js(unsafe { thrown(r) })) } else { Ok(r) } }

    /// A JS symbol
    #[derive(Clone, Copy)]
    pub struct Symbol(Js);
    impl Symbol {
        pub fn new(description: Option<&str>) -> Symbol { Symbol(unsafe { sym_new(match description { Some(d) => crate::js::text(d), None => crate::js::wrap(()) }) }) }
        pub fn description(&self) -> Option<String> { let d = unsafe { sym_desc(self.0) }; if unsafe { is_undef(d) } { None } else { Some(unsafe { str_of(d) }) } }
        pub fn same(&self, o: &Symbol) -> bool { unsafe { eq(self.0, o.0) } }
    }
    impl Key for Symbol { fn key(&self) -> KeyId { KeyId::Addr(0) } fn to_js(&self) -> Js { self.0 } }

    /// A property key: the JS string or symbol itself
    #[derive(Clone, Copy)]
    pub struct PropertyKey(Js);
    impl PropertyKey {
        pub fn str(s: &str) -> PropertyKey { PropertyKey(crate::js::text(s)) }
        pub fn sym(s: &Symbol) -> PropertyKey { PropertyKey(s.0) }
        pub fn index(i: u32) -> PropertyKey { PropertyKey::str(&i.to_string()) }
        pub fn is_symbol(&self) -> bool { unsafe { is_sym(self.0) } }
        pub fn as_str(&self) -> Option<String> { if self.is_symbol() { None } else { Some(unsafe { str_of(self.0) }) } }
        pub fn symbol(&self) -> Option<Symbol> { if self.is_symbol() { Some(Symbol(self.0)) } else { None } }
        pub fn as_index(&self) -> Option<u32> { self.as_str().and_then(|s| array_index(&s)) }
        pub fn to_value(&self) -> Value { Value::with_eq(JsAny(self.0)) }
        pub fn from_value(v: &Value) -> Option<PropertyKey> {
            let j = value_to_js(v);
            if unsafe { is_sym(j) || is_str(j) } { Some(PropertyKey(j)) } else { let n = v.to_number(); if n.fract() == 0.0 && n >= 0.0 { Some(PropertyKey::index(n as u32)) } else { None } }
        }
        /// the JS key
        pub fn raw(&self) -> Js { self.0 }
        pub fn from_raw(k: Js) -> PropertyKey { PropertyKey(k) }
    }
    impl Key for PropertyKey { fn key(&self) -> KeyId { match self.as_str() { Some(s) => KeyId::Text(s), None => KeyId::Addr(0) } } fn to_js(&self) -> Js { self.0 } }

    /// A JS object: the object itself
    #[derive(Clone, Copy)]
    pub struct Object(Js);
    impl Key for Object { fn key(&self) -> KeyId { KeyId::Addr(0) } fn to_js(&self) -> Js { self.0 } }
    fn proto_of(p: Js) -> Option<Object> { if unsafe { is_null(p) } { None } else { Some(Object(p)) } }
    fn proto_js(p: Option<&Object>) -> Js { match p { Some(o) => o.0, None => unsafe { null() } } }
    pub(super) fn desc_from_js(d: Js) -> Option<Descriptor> {
        if unsafe { is_undef(d) } { return None }
        let f = |k: &str| -> Option<Js> { if unsafe { has_prop(d, k) } { Some(unsafe { prop(d, k) }) } else { None } };
        Some(Descriptor {
            value: f("value").map(value_from_js), get: f("get").map(value_from_js), set: f("set").map(value_from_js),
            writable: f("writable").map(|v| unsafe { truthy(v) }), enumerable: f("enumerable").map(|v| unsafe { truthy(v) }), configurable: f("configurable").map(|v| unsafe { truthy(v) }),
        })
    }
    pub(super) fn desc_to_js(d: &Descriptor) -> Js {
        let o = unsafe { obj_new() };
        if let Some(v) = &d.value { unsafe { put(o, "value", value_to_js(v)) } }
        if let Some(v) = &d.get { unsafe { put(o, "get", value_to_js(v)) } }
        if let Some(v) = &d.set { unsafe { put(o, "set", value_to_js(v)) } }
        for (k, v) in [("writable", d.writable), ("enumerable", d.enumerable), ("configurable", d.configurable)] { if let Some(b) = v { unsafe { put(o, k, wrap(b)) } } }
        o
    }
    fn keys_of(a: Js) -> Vec<PropertyKey> { (0..unsafe { len(a) }).map(|i| PropertyKey(unsafe { at(a, i) })).collect() }
    impl Object {
        pub fn new() -> Object { Object(unsafe { obj_new() }) }
        pub fn new_array() -> Object { Object(unsafe { arr_new() }) }
        pub fn create(proto: Option<&Object>) -> Object { Object(unsafe { obj_create(proto_js(proto)) }) }
        pub fn object_prototype() -> Object { Object(unsafe { obj_proto() }) }
        pub fn array_prototype() -> Object { Object(unsafe { arr_proto() }) }
        pub fn same(&self, o: &Object) -> bool { unsafe { eq(self.0, o.0) } }
        pub fn is_array(&self) -> bool { unsafe { is_arr(self.0) } }
        /// (a JS proxy cannot be told apart from its target, by design)
        pub fn is_proxy(&self) -> bool { false }
        pub fn get_with(&self, key: &PropertyKey, receiver: &Value) -> R<Value> { res(unsafe { r_get_in(crate::js::try3(), self.0, key.0, value_to_js(receiver)) }).map(value_from_js) }
        pub fn set_with(&self, key: &PropertyKey, value: Value, receiver: &Value) -> R<bool> { res(unsafe { r_set_in(crate::js::try4(), self.0, key.0, value_to_js(&value), value_to_js(receiver)) }).map(|r| unsafe { truthy(r) }) }
        pub fn has(&self, key: &PropertyKey) -> R<bool> { res(unsafe { r_has_in(crate::js::try2(), self.0, key.0) }).map(|r| unsafe { truthy(r) }) }
        pub fn delete(&self, key: &PropertyKey) -> R<bool> { res(unsafe { r_delete_in(crate::js::try2(), self.0, key.0) }).map(|r| unsafe { truthy(r) }) }
        pub fn own_keys(&self) -> R<Vec<PropertyKey>> { res(unsafe { r_own_keys_in(crate::js::try1(), self.0) }).map(keys_of) }
        pub fn get_own_property_descriptor(&self, key: &PropertyKey) -> R<Option<Descriptor>> { res(unsafe { r_gopd_in(crate::js::try2(), self.0, key.0) }).map(desc_from_js) }
        pub fn define_property(&self, key: &PropertyKey, desc: Descriptor) -> R<bool> { res(unsafe { r_define_in(crate::js::try3(), self.0, key.0, desc_to_js(&desc)) }).map(|r| unsafe { truthy(r) }) }
        pub fn get_prototype_of(&self) -> R<Option<Object>> { res(unsafe { r_proto_in(crate::js::try1(), self.0) }).map(proto_of) }
        pub fn set_prototype_of(&self, proto: Option<Object>) -> R<bool> { res(unsafe { r_set_proto_in(crate::js::try2(), self.0, proto_js(proto.as_ref())) }).map(|r| unsafe { truthy(r) }) }
        pub fn prevent_extensions(&self) -> R<bool> { res(unsafe { r_prevent_in(crate::js::try1(), self.0) }).map(|r| unsafe { truthy(r) }) }
        pub fn is_extensible(&self) -> bool { unsafe { r_is_ext(self.0) } }
        /// the JS object
        pub fn raw(&self) -> Js { self.0 }
        pub fn from_raw(o: Js) -> Object { Object(o) }
    }

    // ---- Proxy: a real one, whose traps call the handler
    unsafe extern "C" {
        // each trap gets its arguments as one array; a Rust `Err` comes back as a throw box
        // (the trap's number first, then its arguments: one array per trap call; the throw boxes' set comes in as $2)
        #[link_name = "js:= ((t, f, s) => { const c = (a) => { const r = f(a); if (s.has(r)) throw r[\"@port/throw\"]; return r; }; return new Proxy(t, { \
            get: (t, k, r) => c([0, k, r]), set: (t, k, v, r) => c([1, k, v, r]), has: (t, k) => c([2, k]), deleteProperty: (t, k) => c([3, k]), \
            ownKeys: () => c([4]), getOwnPropertyDescriptor: (t, k) => c([5, k]), defineProperty: (t, k, d) => c([6, k, d]), \
            getPrototypeOf: () => c([7]), setPrototypeOf: (t, p) => c([8, p]), preventExtensions: () => c([9]) }); })($0, $1, $2)"]
        fn new_proxy(target: Js, f: Js, throw_boxes: Js) -> Js;
    }
    pub fn proxy(target: &Object, handler: Rc<dyn ProxyHandler>) -> Object {
        let t = *target;
        let f = closure1(move |a: Js| -> Js {
            let n = unsafe { at(a, 0) };
            let arg = |i: usize| unsafe { at(a, i) };
            let k = || PropertyKey(arg(1));
            let r: R<Js> = match unsafe { str_of(n) }.as_str() {
                "0" => handler.get(&t, &k(), &value_from_js(arg(2))).map(|v| value_to_js(&v)),
                "1" => handler.set(&t, &k(), value_from_js(arg(2)), &value_from_js(arg(3))).map(wrap),
                "2" => handler.has(&t, &k()).map(wrap),
                "3" => handler.delete_property(&t, &k()).map(wrap),
                "4" => handler.own_keys(&t).map(|ks| { let out = unsafe { arr_new() }; for k in ks { unsafe { push(out, k.0) } } out }),
                "5" => handler.get_own_property_descriptor(&t, &k()).map(|d| match d { Some(d) => desc_to_js(&d), None => crate::js::wrap(()) }),
                "6" => handler.define_property(&t, &k(), desc_from_js(unsafe { desc_copy(arg(2)) }).unwrap_or_default()).map(wrap),
                "7" => handler.get_prototype_of(&t).map(|p| proto_js(p.as_ref())),
                "8" => handler.set_prototype_of(&t, proto_of(arg(1))).map(wrap),
                _ => handler.prevent_extensions(&t).map(wrap),
            };
            match r { Ok(v) => v, Err(e) => unsafe { crate::js::throw_box(thrown_to_js(e)) } }
        });
        Object(unsafe { new_proxy(t.0, f, crate::js::throw_boxes()) })
    }
    pub fn global_this() -> Option<Object> {
        unsafe extern "C" { #[link_name = "js:= globalThis"] fn global() -> Js; }
        Some(Object(unsafe { global() }))
    }
    pub fn from_value(v: &Value) -> Option<Object> {
        if v.is::<Object>() { return Some(v.get::<Object>()) }
        if v.is::<JsAny>() { let j = v.get::<JsAny>().0; if unsafe { is_obj(j) } { return Some(Object(j)) } }
        let _ = cloned::<()>;
        None
    }
}
