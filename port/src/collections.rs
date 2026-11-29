//! `Array`, `Set` (and later `Map`) with JS's semantics; handles, as in JS (cloning shares the collection).
//!
//! * `Array<T>`: indexes past the end, or holes, read as `None` (JS's `undefined`); `set` past the end grows it with
//!   holes; `set_length` truncates or grows. `T` must not be a type JS sees as `undefined` (such as `()`).
//! * `Set<T>`: insertion order; keys compared as JS's SameValueZero does for what `Key` allows (numbers and booleans by
//!   value, strings by text, objects by identity). Iteration sees values added meanwhile and skips ones deleted
//!   before it reaches them, as JS's does.
use crate::obj::{Obj, Trace};
use core::fmt;

/// What JS compares by value or by identity, as a `Map`/`Set` key
pub trait Key: Clone + Trace + 'static {
    #[doc(hidden)]
    fn key(&self) -> KeyId;
    #[cfg(limonite)]
    #[doc(hidden)]
    fn to_js(&self) -> crate::js::Js;
    /// (natively) where a `WeakMap` keeps its entry for this key: inside the key object, so the entry lives exactly as
    /// long as the key does (an ephemeron). `None` (the default): the map holds the key until its entry is deleted.
    #[cfg(not(limonite))]
    #[doc(hidden)]
    fn ephemerons(&self) -> Option<&Ephemerons> { None }
}
#[cfg(not(limonite))]
pub use imp::Ephemerons;
/// On the web a `WeakMap` is JS's own: nothing to keep in the key.
#[cfg(limonite)]
#[derive(Default)]
pub struct Ephemerons;

/// What an `Obj<T>` key offers a `WeakMap` natively. The default (`impl WeakKeyed for T {}`) keeps today's answer: the
/// map holds the key until its entry is deleted. A type that embeds an [`Ephemerons`] field (and traces it) returns
/// it, and its entries then live exactly as long as the object, as in JS. An explicit opt-in, not specialization:
/// every `T` used in an `Obj` key says which it is.
pub trait WeakKeyed {
    #[cfg(not(limonite))]
    fn ephemerons(&self) -> Option<&Ephemerons> { None }
}
#[doc(hidden)]
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum KeyId {
    Addr(usize), Bits(u64), Text(String), Bool(bool), Undefined,
    /// a host's own id for an object it hands out several handles to (a native document's node id): handles with the
    /// same id are the same key, and never equal to a number or a string
    Host(u64),
}

impl<T> WeakKeyed for crate::obj::Slot<T> {}
impl<T> WeakKeyed for core::cell::Cell<T> {}
impl<T: Trace + WeakKeyed> Key for Obj<T> {
    fn key(&self) -> KeyId { KeyId::Addr(self.addr()) }
    #[cfg(limonite)]
    fn to_js(&self) -> crate::js::Js { crate::js::wrap(self.clone()) }
    #[cfg(not(limonite))]
    fn ephemerons(&self) -> Option<&Ephemerons> { (**self).ephemerons() }
}
macro_rules! int_keys { ($($t:ty)*) => { $(
    impl Key for $t {
        fn key(&self) -> KeyId { KeyId::Bits((*self as f64).to_bits()) }
        #[cfg(limonite)]
        fn to_js(&self) -> crate::js::Js { crate::js::wrap(*self) }
    }
)* } }
int_keys!(u8 i8 u16 i16 u32 i32 usize isize);
/// SameValueZero: -0 is 0, NaN is NaN
impl Key for f64 {
    fn key(&self) -> KeyId { KeyId::Bits(if *self == 0.0 { 0 } else if self.is_nan() { f64::NAN.to_bits() } else { self.to_bits() }) }
    #[cfg(limonite)]
    fn to_js(&self) -> crate::js::Js { crate::js::wrap(*self) }
}
/// a `Value` as JS keys it: numbers, strings, booleans and `undefined` by value (an `i32` 1 and an `f64` 1.0 are the
/// same key, as in JS), anything else by identity. (On the web "anything else" is keyed by its JS representation,
/// which for a Rust type represented as a JS number, a fieldless enum say, is by value: a rare difference.)
impl Key for crate::obj::Value {
    fn key(&self) -> KeyId { self.key_id() }
    #[cfg(limonite)]
    fn to_js(&self) -> crate::js::Js { self.key_js() }
}
/// strings by their text
impl Key for String {
    fn key(&self) -> KeyId { KeyId::Text(self.clone()) }
    #[cfg(limonite)]
    fn to_js(&self) -> crate::js::Js { crate::js::text(self) }
}
/// a thrown value by identity, as JS keys an object
impl Key for crate::thrown::Thrown {
    fn key(&self) -> KeyId { KeyId::Addr(self.addr()) }
    #[cfg(limonite)]
    fn to_js(&self) -> crate::js::Js { crate::js::wrap(self.clone()) }
}
impl Key for bool {
    fn key(&self) -> KeyId { KeyId::Bool(*self) }
    #[cfg(limonite)]
    fn to_js(&self) -> crate::js::Js { crate::js::wrap(*self) }
}

// ---- Array

pub use imp::{Array, Map, Set, WeakMap, WeakSet};

impl<T: Clone + Trace> Array<T> {
    /// `arr.length === 0`
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    /// `for (const x of arr)`: holes skipped; reads the length each step, as JS does
    pub fn for_each(&self, mut f: impl FnMut(T)) { let mut i = 0; while i < self.len() { if let Some(v) = self.get(i) { f(v) } i += 1 } }
}
impl<T: Clone + Trace + PartialEq> Array<T> {
    /// `arr.indexOf(x)` (`-1` is `None`); compared with `PartialEq`, which is `===` for `Obj` handles
    pub fn index_of(&self, x: &T) -> Option<usize> { (0..self.len()).find(|&i| self.get(i).as_ref() == Some(x)) }
    /// `arr.lastIndexOf(x)`
    pub fn last_index_of(&self, x: &T) -> Option<usize> { (0..self.len()).rev().find(|&i| self.get(i).as_ref() == Some(x)) }
    /// `arr.includes(x)`
    pub fn includes(&self, x: &T) -> bool { self.index_of(x).is_some() }
}
impl<T: Clone + Trace> Default for Array<T> { fn default() -> Self { Array::new() } }
impl<T: Key> Default for WeakSet<T> { fn default() -> Self { WeakSet::new() } }
impl<T: Clone + Trace> fmt::Debug for Array<T> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "Array(len {})", self.len()) } }
impl<T: Key> Default for Set<T> { fn default() -> Self { Set::new() } }
impl<K: Key, V: Clone + Trace> Default for Map<K, V> { fn default() -> Self { Map::new() } }
impl<K: Key, V: Clone + Trace> Default for WeakMap<K, V> { fn default() -> Self { WeakMap::new() } }
impl<T: Key> fmt::Debug for Set<T> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "Set(size {})", self.size()) } }

#[cfg(not(limonite))]
mod imp {
    use super::{Key, KeyId};
    use crate::obj::{Obj, Slot, Trace};
    use std::collections::HashMap;

    /// A JS array (a handle: clones share it)
    pub struct Array<T: Trace>(Obj<Slot<Vec<Option<T>>>>);
    impl<T: Trace> Clone for Array<T> { fn clone(&self) -> Self { Array(self.0.clone()) } }
    impl<T: Clone + Trace> Array<T> {
        pub fn new() -> Array<T> { Array(Obj::new(Slot::new(vec![]))) }
        fn v<R>(&self, f: impl FnOnce(&mut Vec<Option<T>>) -> R) -> R { let mut v = self.0.take(); let r = f(&mut v); self.0.set(v); r }
        /// `arr.length`
        pub fn len(&self) -> usize { self.0.with(|v| v.len()) }
        /// `arr[i]`
        pub fn get(&self, i: usize) -> Option<T> { self.0.with(|v| v.get(i).cloned().flatten()) }
        /// `arr[i] = x`
        pub fn set(&self, i: usize, x: T) { self.v(|v| { if i >= v.len() { v.resize_with(i + 1, || None) } v[i] = Some(x) }) }
        /// `arr[i] = undefined` (a hole)
        pub fn clear_at(&self, i: usize) { self.v(|v| if i < v.len() { v[i] = None }) }
        /// `arr.length = n`
        pub fn set_length(&self, n: usize) { self.v(|v| v.resize_with(n, || None)) }
        /// `arr.push(x)`
        pub fn push(&self, x: T) { self.v(|v| v.push(Some(x))) }
        /// `arr.pop()`
        pub fn pop(&self) -> Option<T> { self.v(|v| v.pop().flatten()) }
        /// `arr.splice(start, deleteCount, ...items)`: the removed elements, as a new array
        pub fn splice(&self, start: usize, delete_count: usize, items: impl IntoIterator<Item = T>) -> Array<T> {
            let out = Array::new();
            let removed: Vec<Option<T>> = self.v(|v| { let s = start.min(v.len()); let e = (s + delete_count).min(v.len()); v.splice(s..e, items.into_iter().map(Some)).collect() });
            out.0.set(removed);
            out
        }
    }

    /// A JS `WeakSet`: a `WeakMap` to `true` (see there)
    pub struct WeakSet<T: Trace>(WeakMap<T, bool>);
    impl<T: Trace> Clone for WeakSet<T> { fn clone(&self) -> Self { WeakSet(self.0.clone()) } }
    impl<T: Trace> Trace for WeakSet<T> {
        fn trace(&self, t: &mut gcmodule::Tracer) { self.0.trace(t) }
        fn is_type_tracked() -> bool { true }
    }
    impl<T: Key> WeakSet<T> {
        pub fn new() -> WeakSet<T> { WeakSet(WeakMap::new()) }
        pub fn has(&self, x: &T) -> bool { self.0.has(x) }
        pub fn add(&self, x: T) { self.0.set(x, true) }
        pub fn delete(&self, x: &T) -> bool { self.0.delete(x) }
    }
    impl<T: Trace> Trace for Array<T> {
        fn trace(&self, t: &mut gcmodule::Tracer) { self.0.trace(t) }
        fn is_type_tracked() -> bool { true }
    }

    struct MapData<K, V> { items: Vec<Option<(K, V)>>, index: HashMap<KeyId, usize>, live: usize }
    /// A JS `Map` (a handle): insertion order; iteration sees entries added meanwhile, as JS's does
    pub struct Map<K: Trace, V: Trace>(Obj<Slot<MapData<K, V>>>);
    impl<K: Trace, V: Trace> Clone for Map<K, V> { fn clone(&self) -> Self { Map(self.0.clone()) } }
    impl<K: Trace, V: Trace> Trace for MapData<K, V> {
        fn trace(&self, t: &mut gcmodule::Tracer) { for (k, v) in self.items.iter().flatten() { k.trace(t); v.trace(t) } }
        fn is_type_tracked() -> bool { K::is_type_tracked() || V::is_type_tracked() }
    }
    impl<K: Trace, V: Trace> Trace for Map<K, V> {
        fn trace(&self, t: &mut gcmodule::Tracer) { self.0.trace(t) }
        fn is_type_tracked() -> bool { true }
    }
    impl<K: Key, V: Clone + Trace> Map<K, V> {
        pub fn new() -> Map<K, V> { Map(Obj::new(Slot::new(MapData { items: vec![], index: HashMap::new(), live: 0 }))) }
        fn d<R>(&self, f: impl FnOnce(&mut MapData<K, V>) -> R) -> R {
            let mut d = self.0.replace(MapData { items: vec![], index: HashMap::new(), live: 0 });
            let r = f(&mut d);
            self.0.set(d);
            r
        }
        /// `map.size`
        pub fn size(&self) -> usize { self.0.with(|d| d.live) }
        pub fn has(&self, k: &K) -> bool { self.0.with(|d| d.index.contains_key(&k.key())) }
        /// `map.get(k)`
        pub fn get(&self, k: &K) -> Option<V> { self.0.with(|d| d.index.get(&k.key()).and_then(|&i| d.items[i].as_ref().map(|e| e.1.clone()))) }
        /// `map.set(k, v)`: a new key goes last; an existing one keeps its place
        pub fn set(&self, k: K, v: V) {
            self.d(|d| { let id = k.key(); match d.index.get(&id) { Some(&i) => d.items[i] = Some((k, v)), None => { d.index.insert(id, d.items.len()); d.items.push(Some((k, v))); d.live += 1 } } })
        }
        pub fn delete(&self, k: &K) -> bool { self.d(|d| match d.index.remove(&k.key()) { Some(i) => { d.items[i] = None; d.live -= 1; true } None => false }) }
        pub fn clear(&self) { self.d(|d| { for e in d.items.iter_mut() { *e = None } d.index.clear(); d.live = 0 }) }
        /// `for (const [k, v] of map)`
        pub fn for_each(&self, mut f: impl FnMut(K, V)) {
            let mut i = 0;
            loop {
                let next = self.0.with(|d| if i < d.items.len() { Some(d.items[i].clone()) } else { None });
                match next { None => break, Some(Some((k, v))) => f(k, v), Some(None) => {} }
                i += 1;
            }
        }
    }

    /// A JS `WeakMap`. Natively, for a key that is an `Object` the entry is kept in the key object itself (an
    /// ephemeron: it lives while the key does, whatever references the map, and the value is traced as the key's), so
    /// a key nothing else reaches is freed with its entry, as in JS. Other keys (an `Obj`, a number) are held by the map
    /// until their entries are deleted: the same answers as JS, only memory differs. A WeakMap cannot be iterated or
    /// counted.
    pub struct WeakMap<K: Trace, V: Trace> { id: u64, held: Map<K, V> }
    impl<K: Trace, V: Trace> Clone for WeakMap<K, V> { fn clone(&self) -> Self { WeakMap { id: self.id, held: self.held.clone() } } }
    impl<K: Trace, V: Trace> Trace for WeakMap<K, V> {
        fn trace(&self, t: &mut gcmodule::Tracer) { self.held.trace(t) }
        fn is_type_tracked() -> bool { true }
    }
    impl<K: Key, V: Clone + Trace> WeakMap<K, V> {
        pub fn new() -> WeakMap<K, V> {
            // (an id never reused: an entry outliving its map can never answer for another)
            crate::thread_local! { static NEXT: core::cell::Cell<u64> = const { core::cell::Cell::new(1) }; }
            WeakMap { id: NEXT.with(|n| { let id = n.get(); n.set(id + 1); id }), held: Map::new() }
        }
        pub fn has(&self, k: &K) -> bool { match k.ephemerons() { Some(e) => e.get(self.id).is_some(), None => self.held.has(k) } }
        pub fn get(&self, k: &K) -> Option<V> { match k.ephemerons() { Some(e) => e.get(self.id).map(|v| v.get::<V>()), None => self.held.get(k) } }
        pub fn set(&self, k: K, v: V) { match k.ephemerons() { Some(e) => e.set(self.id, crate::obj::Value::new(v)), None => self.held.set(k, v) } }
        pub fn delete(&self, k: &K) -> bool { match k.ephemerons() { Some(e) => e.delete(self.id), None => self.held.delete(k) } }
    }

    /// An object's entries in `WeakMap`s (by map id), owned and traced by the object
    #[doc(hidden)]
    #[derive(Default)]
    pub struct Ephemerons(Slot<Vec<(u64, crate::obj::Value)>>);
    impl Trace for Ephemerons {
        fn trace(&self, t: &mut gcmodule::Tracer) { self.0.with(|es| for (_, v) in es { v.trace(t) }) }
        fn is_type_tracked() -> bool { true }
    }
    impl Ephemerons {
        fn get(&self, id: u64) -> Option<crate::obj::Value> { self.0.with(|es| es.iter().find(|e| e.0 == id).map(|e| e.1.clone())) }
        fn set(&self, id: u64, v: crate::obj::Value) {
            let mut es = self.0.take();
            match es.iter_mut().find(|e| e.0 == id) { Some(e) => e.1 = v, None => es.push((id, v)) }
            drop(self.0.replace(es));
        }
        fn delete(&self, id: u64) -> bool {
            let mut es = self.0.take();
            let n = es.len();
            es.retain(|e| e.0 != id);
            let gone = es.len() != n;
            drop(self.0.replace(es));
            gone
        }
    }

    struct SetData<T> { items: Vec<Option<T>>, index: HashMap<KeyId, usize>, live: usize }
    /// A JS `Set` (a handle)
    pub struct Set<T: Trace>(Obj<Slot<SetData<T>>>);
    impl<T: Trace> Clone for Set<T> { fn clone(&self) -> Self { Set(self.0.clone()) } }
    impl<T: Trace> Trace for SetData<T> {
        fn trace(&self, t: &mut gcmodule::Tracer) { for v in self.items.iter().flatten() { v.trace(t) } }
        fn is_type_tracked() -> bool { T::is_type_tracked() }
    }
    impl<T: Trace> Trace for Set<T> {
        fn trace(&self, t: &mut gcmodule::Tracer) { self.0.trace(t) }
        fn is_type_tracked() -> bool { true }
    }
    impl<T: Key> Set<T> {
        pub fn new() -> Set<T> { Set(Obj::new(Slot::new(SetData { items: vec![], index: HashMap::new(), live: 0 }))) }
        fn d<R>(&self, f: impl FnOnce(&mut SetData<T>) -> R) -> R {
            let mut d = self.0.replace(SetData { items: vec![], index: HashMap::new(), live: 0 });
            let r = f(&mut d);
            self.0.set(d);
            r
        }
        /// `set.size`
        pub fn size(&self) -> usize { self.0.with(|d| d.live) }
        /// `set.has(x)`
        pub fn has(&self, x: &T) -> bool { self.0.with(|d| d.index.contains_key(&x.key())) }
        /// `set.add(x)`
        pub fn add(&self, x: T) {
            self.d(|d| { let k = x.key(); if !d.index.contains_key(&k) { d.index.insert(k, d.items.len()); d.items.push(Some(x)); d.live += 1 } })
        }
        /// `set.delete(x)`: whether it was there
        pub fn delete(&self, x: &T) -> bool {
            self.d(|d| match d.index.remove(&x.key()) { Some(i) => { d.items[i] = None; d.live -= 1; true } None => false })
        }
        /// `set.clear()`: a loop over the set in progress sees only values added after
        pub fn clear(&self) { self.d(|d| { for v in d.items.iter_mut() { *v = None } d.index.clear(); d.live = 0 }) }
        /// `for (const x of set)`
        pub fn for_each(&self, mut f: impl FnMut(T)) {
            let mut i = 0;
            loop {
                let next = self.0.with(|d| if i < d.items.len() { Some(d.items[i].clone()) } else { None });
                match next { None => break, Some(Some(v)) => f(v), Some(None) => {} }
                i += 1;
            }
            // compact when nothing points into the list (deleted slots kept only for loops in progress)
            self.d(|d| if d.live * 2 < d.items.len() && d.items.len() > 16 {
                d.items.retain(|v| v.is_some());
                d.index.clear();
                for (i, v) in d.items.iter().enumerate() { d.index.insert(v.as_ref().unwrap().key(), i); }
            });
        }
    }
}

#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use super::Key;
    use crate::js::{cloned, closure1, wrap, Js};
    use core::marker::PhantomData;

    unsafe extern "C" {
        #[link_name = "js:= []"] fn arr_new() -> Js;
        #[link_name = "js:= $0.length"] fn arr_len(a: Js) -> usize;
        #[link_name = "js:= $0[$1] === undefined"] fn arr_hole(a: Js, i: usize) -> bool;
        #[link_name = "js:= $0[$1]"] fn arr_get(a: Js, i: usize) -> Js;
        #[link_name = "js:= ($0[$1] = $2, undefined)"] fn arr_set(a: Js, i: usize, v: Js);
        #[link_name = "js:= ($0[$1] = undefined)"] fn arr_clear(a: Js, i: usize);
        #[link_name = "js:= ($0.length = $1, undefined)"] fn arr_set_len(a: Js, n: usize);
        #[link_name = "js:= ($0.push($1), undefined)"] fn arr_push(a: Js, v: Js);
        #[link_name = "js:= $0.pop()"] fn arr_pop(a: Js) -> Js;
        #[link_name = "js:= $0 === undefined"] fn is_undef(v: Js) -> bool;
        #[link_name = "js:= new Map()"] fn set_new() -> Js;
        #[link_name = "js:= $0.size"] fn set_size(s: Js) -> usize;
        #[link_name = "js:= $0.has($1)"] fn set_has(s: Js, k: Js) -> bool;
        #[link_name = "js:= ($0.has($1) || $0.set($1, $2), undefined)"] fn set_add(s: Js, k: Js, v: Js);
        #[link_name = "js:= $0.delete($1)"] fn set_delete(s: Js, k: Js) -> bool;
        #[link_name = "js:= $0.clear()"] fn set_clear(s: Js);
        #[link_name = "js:= { for (const v of $0.values()) $1(v); }"] fn set_each(s: Js, f: Js);
        #[link_name = "js:= ($0.add($1), undefined)"] fn wset_add(s: Js, k: Js);
    }

    /// A JS array
    pub struct Array<T: 'static> { js: Js, _t: PhantomData<fn() -> T> }
    impl<T> Clone for Array<T> { fn clone(&self) -> Self { Array { js: self.js, _t: PhantomData } } }
    impl<T: Clone + crate::obj::Trace> Array<T> {
        pub fn new() -> Array<T> { Array { js: unsafe { arr_new() }, _t: PhantomData } }
        pub fn len(&self) -> usize { unsafe { arr_len(self.js) } }
        pub fn get(&self, i: usize) -> Option<T> { if unsafe { arr_hole(self.js, i) } { None } else { Some(cloned::<T>(unsafe { arr_get(self.js, i) })) } }
        pub fn set(&self, i: usize, x: T) { unsafe { arr_set(self.js, i, wrap(x)) } }
        pub fn clear_at(&self, i: usize) { unsafe { arr_clear(self.js, i) } }
        pub fn set_length(&self, n: usize) { unsafe { arr_set_len(self.js, n) } }
        pub fn push(&self, x: T) { unsafe { arr_push(self.js, wrap(x)) } }
        pub fn pop(&self) -> Option<T> { let v = unsafe { arr_pop(self.js) }; if unsafe { is_undef(v) } { None } else { Some(cloned::<T>(v)) } }
        pub fn splice(&self, start: usize, delete_count: usize, items: impl IntoIterator<Item = T>) -> Array<T> {
            let add = Array::<T>::new();
            for x in items { add.push(x) }
            Array { js: unsafe { arr_splice(self.js, start, delete_count, add.js) }, _t: PhantomData }
        }
    }
    unsafe extern "C" {
        #[link_name = "js:= $0.splice($1, $2, ...$3)"] fn arr_splice(a: Js, s: usize, n: usize, items: Js) -> Js;
        #[link_name = "js:= new WeakSet()"] fn wset_new() -> Js;
    }
    /// A JS `WeakSet`
    pub struct WeakSet<T: 'static> { js: Js, _t: PhantomData<fn() -> T> }
    impl<T> Clone for WeakSet<T> { fn clone(&self) -> Self { WeakSet { js: self.js, _t: PhantomData } } }
    impl<T: Key> WeakSet<T> {
        pub fn new() -> WeakSet<T> { WeakSet { js: unsafe { wset_new() }, _t: PhantomData } }
        pub fn has(&self, x: &T) -> bool { unsafe { set_has(self.js, x.to_js()) } }
        pub fn add(&self, x: T) { unsafe { wset_add(self.js, x.to_js()) } }
        pub fn delete(&self, x: &T) -> bool { unsafe { set_delete(self.js, x.to_js()) } }
    }

    unsafe extern "C" {
        #[link_name = "js:= new Map()"] fn map_new() -> Js;
        #[link_name = "js:= new WeakMap()"] fn wmap_new() -> Js;
        #[link_name = "js:= $0.has($1)"] fn map_has(m: Js, k: Js) -> bool;
        #[link_name = "js:= $0.get($1)"] fn map_get(m: Js, k: Js) -> Js;
        #[link_name = "js:= ($0.set($1, $2), undefined)"] fn map_set(m: Js, k: Js, v: Js);
        #[link_name = "js:= { for (const p of $0.values()) $1(p); }"] fn map_each(m: Js, f: Js);
        #[link_name = "js:= [$0, $1]"] fn pair(k: Js, v: Js) -> Js;
        #[link_name = "js:= $0[0]"] fn pair0(p: Js) -> Js;
        #[link_name = "js:= $0[1]"] fn pair1(p: Js) -> Js;
    }
    /// A JS `Map`
    pub struct Map<K: 'static, V: 'static> { js: Js, _t: PhantomData<fn() -> (K, V)> }
    impl<K, V> Clone for Map<K, V> { fn clone(&self) -> Self { Map { js: self.js, _t: PhantomData } } }
    impl<K: Key, V: Clone + 'static> Map<K, V> {
        pub fn new() -> Map<K, V> { Map { js: unsafe { map_new() }, _t: PhantomData } }
        pub fn size(&self) -> usize { unsafe { set_size(self.js) } }
        pub fn has(&self, k: &K) -> bool { unsafe { map_has(self.js, k.to_js()) } }
        pub fn get(&self, k: &K) -> Option<V> { let kj = k.to_js(); if unsafe { map_has(self.js, kj) } { Some(cloned::<V>(unsafe { pair1(map_get(self.js, kj)) })) } else { None } }
        /// (each entry holds the Rust key and value, as `[k, v]`, under the key's JS form)
        pub fn set(&self, k: K, v: V) { let kj = k.to_js(); unsafe { map_set(self.js, kj, pair(wrap(k), wrap(v))) } }
        pub fn delete(&self, k: &K) -> bool { unsafe { set_delete(self.js, k.to_js()) } }
        pub fn clear(&self) { unsafe { set_clear(self.js) } }
        pub fn for_each(&self, f: impl FnMut(K, V)) {
            let mut f = f;
            let fp: *mut dyn FnMut(K, V) = &mut f as &mut dyn FnMut(K, V);
            let fp: *mut (dyn FnMut(K, V) + 'static) = unsafe { core::mem::transmute(fp) };
            unsafe { map_each(self.js, closure1(move |p: Js| (*fp)(cloned::<K>(pair0(p)), cloned::<V>(pair1(p))))) }
        }
    }
    /// A JS `WeakMap`
    pub struct WeakMap<K: 'static, V: 'static> { js: Js, _t: PhantomData<fn() -> (K, V)> }
    impl<K, V> Clone for WeakMap<K, V> { fn clone(&self) -> Self { WeakMap { js: self.js, _t: PhantomData } } }
    impl<K: Key, V: Clone + 'static> WeakMap<K, V> {
        pub fn new() -> WeakMap<K, V> { WeakMap { js: unsafe { wmap_new() }, _t: PhantomData } }
        pub fn has(&self, k: &K) -> bool { unsafe { map_has(self.js, k.to_js()) } }
        pub fn get(&self, k: &K) -> Option<V> { let kj = k.to_js(); if unsafe { map_has(self.js, kj) } { Some(cloned::<V>(unsafe { map_get(self.js, kj) })) } else { None } }
        pub fn set(&self, k: K, v: V) { unsafe { map_set(self.js, k.to_js(), wrap(v)) } }
        pub fn delete(&self, k: &K) -> bool { unsafe { set_delete(self.js, k.to_js()) } }
    }

    /// A JS `Set`
    pub struct Set<T: 'static> { js: Js, _t: PhantomData<fn() -> T> }
    impl<T> Clone for Set<T> { fn clone(&self) -> Self { Set { js: self.js, _t: PhantomData } } }
    impl<T: Key> Set<T> {
        pub fn new() -> Set<T> { Set { js: unsafe { set_new() }, _t: PhantomData } }
        pub fn size(&self) -> usize { unsafe { set_size(self.js) } }
        pub fn has(&self, x: &T) -> bool { unsafe { set_has(self.js, x.to_js()) } }
        pub fn add(&self, x: T) { unsafe { set_add(self.js, x.to_js(), wrap(x)) } }
        pub fn delete(&self, x: &T) -> bool { unsafe { set_delete(self.js, x.to_js()) } }
        pub fn clear(&self) { unsafe { set_clear(self.js) } }
        pub fn for_each(&self, f: impl FnMut(T)) {
            // the closure is called during this call only, so it may borrow
            let mut f = f;
            let fp: *mut dyn FnMut(T) = &mut f as &mut dyn FnMut(T);
            let fp: *mut (dyn FnMut(T) + 'static) = unsafe { core::mem::transmute(fp) };
            unsafe { set_each(self.js, closure1(move |v: Js| (*fp)(cloned::<T>(v)))) }
        }
    }
}
