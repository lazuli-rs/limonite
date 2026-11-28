//! Cycles through closures and values (natively freed by the cycle collector, never while reachable), object values
//! keyed by the object, and an array's `length` defined as JS defines it. Runs natively and compiled to JS; what the
//! collector frees is checked natively only (on the web JS's collector does it, unobservably).
use port::{Descriptor, Func, Object, PropertyKey, Set, Map, Symbol, Value};

fn k(s: &str) -> PropertyKey { PropertyKey::str(s) }
fn num(n: f64) -> Value { Value::with_eq(n) }

// ---- object values keyed by the object

// const o = {}; const s = new Set([o, o]); s.has(o), s.size   →  true 1
#[test]
fn object_values_are_one_key() {
    let o = Object::new();
    let s: Set<Value> = Set::new();
    s.add(o.to_value());
    s.add(o.to_value());
    assert!(s.has(&o.to_value()));
    assert_eq!(s.size(), 1);
    s.add(Object::new().to_value());
    assert_eq!(s.size(), 2);
    let m: Map<Value, f64> = Map::new();
    m.set(o.to_value(), 1.0);
    m.set(o.to_value(), 2.0);
    assert_eq!(m.size(), 1);
    assert_eq!(m.get(&o.to_value()), Some(2.0));
    assert!(o.to_value().strict_eq(&o.to_value()));
}

// two Values of one Obj handle (`Value::keyed`): `===`, and one key
#[test]
fn obj_values_are_one_key() {
    let a = port::Obj::new(port::Slot::new(0u32));
    let b = port::Obj::new(port::Slot::new(0u32));
    let s: Set<Value> = Set::new();
    s.add(Value::keyed(a.clone()));
    assert!(s.has(&Value::keyed(a.clone())));
    assert!(!s.has(&Value::keyed(b.clone())));
    assert!(Value::keyed(a.clone()).strict_eq(&Value::keyed(a.clone())));
    assert!(!Value::keyed(a.clone()).strict_eq(&Value::keyed(b)));
}

// const sym = Symbol("s"); new Set([sym, sym]).size   →  1
#[test]
fn symbol_values_are_one_key() {
    let sym = Symbol::new(Some("s"));
    let s: Set<Value> = Set::new();
    s.add(PropertyKey::sym(&sym).to_value());
    s.add(PropertyKey::sym(&sym).to_value());
    assert_eq!(s.size(), 1);
    s.add(PropertyKey::sym(&Symbol::new(Some("s"))).to_value());
    assert_eq!(s.size(), 2);
}

// ---- Func::traced

#[test]
fn traced_functions_call_their_body() {
    let o = Object::new();
    o.set(&k("x"), num(2.0)).unwrap();
    let f: Func<dyn Fn(&Value) -> f64> = Func::traced(o.clone(), |o: &Object, v: &Value| o.get(&k("x")).unwrap().to_number() * v.to_number());
    assert_eq!(f(&num(3.0)), 6.0);
    let g = f.clone();
    assert!(g.same(&f));
    let h: Func<dyn Fn() -> f64> = Func::traced(5.0f64, |n: &f64| *n);
    assert_eq!(h(), 5.0);
    let p: Func<dyn Fn(Value, Value) -> f64> = Func::traced((), |_: &(), a: Value, b: Value| a.to_number() + b.to_number());
    assert_eq!(p(num(1.0), num(2.0)), 3.0);
}

// ---- an array's length (Reflect.defineProperty(a, "length", desc))

fn len(a: &Object) -> f64 { a.get(&k("length")).unwrap().to_number() }
fn array(n: u32) -> Object { let a = Object::new_array(); for i in 0..n { a.set(&PropertyKey::index(i), num(i as f64)).unwrap(); } a }
fn length(v: Option<Value>) -> Descriptor { Descriptor { value: v, ..Default::default() } }

// const a = [0, 1, 2]; Reflect.defineProperty(a, "length", { value: 1, writable: true, enumerable: false,
//   configurable: false }), a.length, 1 in a   →  true 1 false
// Reflect.defineProperty(a, "length", { value: 4 }), a.length, 2 in a   →  true 4 false
#[test]
fn define_length_truncates_and_extends() {
    let a = array(3);
    let d = Descriptor { value: Some(num(1.0)), writable: Some(true), enumerable: Some(false), configurable: Some(false), ..Default::default() };
    assert!(a.define_property(&k("length"), d).unwrap());
    assert_eq!(len(&a), 1.0);
    assert!(!a.has(&PropertyKey::index(1)).unwrap());
    assert!(a.define_property(&k("length"), length(Some(num(4.0)))).unwrap());
    assert_eq!(len(&a), 4.0);
    assert!(!a.has(&PropertyKey::index(2)).unwrap());
    // its own descriptor, defined back: no change
    let own = a.get_own_property_descriptor(&k("length")).unwrap().unwrap();
    assert!(a.define_property(&k("length"), own).unwrap());
    assert_eq!(len(&a), 4.0);
    // no value: nothing to change
    assert!(a.define_property(&k("length"), Descriptor { writable: Some(true), ..Default::default() }).unwrap());
    assert_eq!(len(&a), 4.0);
}

// Reflect.defineProperty(a, "length", { value: 2, configurable: true })   →  false (a.length stays 3)
// Reflect.defineProperty(a, "length", { enumerable: true })   →  false
#[test]
fn define_length_refuses_what_cannot_change() {
    let a = array(3);
    assert!(!a.define_property(&k("length"), Descriptor { value: Some(num(2.0)), configurable: Some(true), ..Default::default() }).unwrap());
    assert!(!a.define_property(&k("length"), Descriptor { enumerable: Some(true), ..Default::default() }).unwrap());
    assert_eq!(len(&a), 3.0);
}

// Reflect.defineProperty(a, "length", { value: -1 }) / { value: 1.5 } / { value: 2 ** 32 } / { value: undefined }
//   →  RangeError: Invalid array length; and before the flags: { value: -1, configurable: true }  →  RangeError
#[test]
fn define_length_range_errors() {
    let a = array(3);
    for v in [num(-1.0), num(1.5), num(4294967296.0), Value::undefined(), num(f64::NAN)] {
        let e = a.define_property(&k("length"), length(Some(v))).unwrap_err();
        #[cfg(not(limonite))]
        assert!(e.is::<port::RangeError>());
        #[cfg(limonite)]
        assert_eq!(e.js_message().as_deref(), Some("Invalid array length"));
    }
    assert!(a.define_property(&k("length"), Descriptor { value: Some(num(-1.0)), configurable: Some(true), ..Default::default() }).is_err());
    // a.length = 1.5   →  RangeError too
    assert!(a.set(&k("length"), num(1.5)).is_err());
    assert_eq!(len(&a), 3.0);
}

// natively a non-writable length is not supported: it fails at once (JS: true, and the length is frozen)
#[cfg(not(limonite))]
#[test]
fn define_length_non_writable_fails_fast() {
    let a = array(3);
    let e = a.define_property(&k("length"), Descriptor { value: Some(num(1.0)), writable: Some(false), ..Default::default() }).unwrap_err();
    assert!(format!("{e:?}").contains("non-writable array length"), "{e:?}");
    assert_eq!(len(&a), 3.0);
}

// ---- what the collector frees (natively)

#[cfg(not(limonite))]
mod collector {
    use super::*;
    use port::{collect, Obj, Slot, Trace};
    use std::cell::Cell;
    use std::rc::Rc;

    /// counts drops
    #[derive(Clone)]
    struct Probe(Rc<Cell<u32>>);
    impl Drop for Probe { fn drop(&mut self) { self.0.set(self.0.get() + 1) } }
    impl Trace for Probe { fn is_type_tracked() -> bool { false } }

    type F = Func<dyn Fn() -> u32>;
    struct Node { v: Slot<Option<Value>>, f: Slot<Option<F>>, n: u32, _probe: Probe }
    impl port::WeakKeyed for Node {}
    impl Trace for Node {
        fn trace(&self, t: &mut gcmodule::Tracer) { self.v.trace(t); self.f.trace(t) }
        fn is_type_tracked() -> bool { true }
    }
    fn node(drops: &Rc<Cell<u32>>, n: u32) -> Obj<Node> {
        Obj::new(Node { v: Slot::new(None), f: Slot::new(None), n, _probe: Probe(drops.clone()) })
    }
    /// a traced function reading `of`'s number
    fn reader(of: &Obj<Node>) -> F { Func::traced(of.clone(), |o: &Obj<Node>| o.n) }

    // a → f → a, through a traced closure's captures
    #[test]
    fn cycle_through_a_traced_closure_is_freed() {
        let drops = Rc::new(Cell::new(0));
        let a = node(&drops, 1);
        a.f.set(Some(reader(&a)));
        assert_eq!(a.f.get().unwrap()(), 1);
        drop(a);
        assert_eq!(drops.get(), 0);
        assert_eq!(collect(), 2); // the node and the function's node
        assert_eq!(drops.get(), 1);
    }

    // a → Value(b) → b → Value(a) → a: one value a handle in place (`keyed`), the other a box (`new`)
    #[test]
    fn cycle_through_values_is_freed() {
        let drops = Rc::new(Cell::new(0));
        let (a, b) = (node(&drops, 1), node(&drops, 2));
        a.v.set(Some(Value::keyed(b.clone())));
        b.v.set(Some(Value::new(a.clone())));
        drop((a, b));
        assert_eq!(collect(), 3); // two nodes, one value box
        assert_eq!(drops.get(), 2);
    }

    // one boxed Value shared by both nodes of a cycle (and holding one of them): each holder counts one edge to the
    // value's own node, so the shared value is counted right and all is freed
    #[test]
    fn shared_value_in_a_cycle_is_freed() {
        let drops = Rc::new(Cell::new(0));
        let (a, b) = (node(&drops, 1), node(&drops, 2));
        let v = Value::new(a.clone());
        a.v.set(Some(v.clone()));
        b.v.set(Some(v));
        a.f.set(Some(reader(&b)));
        drop((a, b));
        assert_eq!(collect(), 4);
        assert_eq!(drops.get(), 2);
    }

    // a value held inside a closure the collector cannot see, or by the caller: what it reaches is never freed
    #[test]
    fn reachable_through_unseen_holders_is_kept() {
        let drops = Rc::new(Cell::new(0));
        // the caller keeps a clone of the traced function: its node, and the node it captured, stay
        let a = node(&drops, 7);
        let f = reader(&a);
        a.f.set(Some(f.clone()));
        drop(a);
        assert_eq!(collect(), 0);
        assert_eq!(f(), 7);
        // the caller keeps a clone of a value in a cycle
        let (b, c) = (node(&drops, 1), node(&drops, 2));
        let v = Value::new(c.clone());
        b.v.set(Some(v.clone()));
        c.v.set(Some(Value::keyed(b.clone())));
        // and an untraced closure (`from_rc`) holds a value of another cycle
        let d = node(&drops, 3);
        d.v.set(Some(Value::keyed(d.clone())));
        let dv = Value::new(d.clone());
        let g: F = Func::from_rc(Rc::new(move || dv.get::<Obj<Node>>().n));
        drop((b, c, d));
        assert_eq!(collect(), 0);
        assert_eq!(drops.get(), 0);
        assert_eq!(v.get::<Obj<Node>>().n, 2);
        assert_eq!(g(), 3);
        // released: all of it goes
        drop((f, v, g));
        assert_eq!(collect(), 6); // four nodes; one function; one value box (the closure's went with it)
        assert_eq!(drops.get(), 4);
    }

    // a cycle through an untraced closure (`Func::from_rc`) is not freed: a leak, never a free of something live
    #[test]
    fn cycle_through_an_untraced_closure_is_kept() {
        let drops = Rc::new(Cell::new(0));
        let a = node(&drops, 1);
        let a2 = a.clone();
        a.f.set(Some(Func::from_rc(Rc::new(move || a2.n))));
        let weak_view = a.clone();
        drop(a);
        assert_eq!(collect(), 0);
        assert_eq!(drops.get(), 0);
        weak_view.f.set(None); // break it by hand
        drop(weak_view);
        assert_eq!(drops.get(), 1);
    }

    // object properties are traced: o.self = o is freed
    #[test]
    fn object_property_cycle_is_freed() {
        let o = Object::new();
        o.set(&k("self"), o.to_value()).unwrap();
        let arr = Object::new_array();
        arr.set(&PropertyKey::index(0), o.to_value()).unwrap();
        o.set(&k("arr"), arr.to_value()).unwrap();
        drop((o, arr));
        assert_eq!(collect(), 2); // two objects (an object's value is the object handle itself)
    }

    // a proxy handler shared with a holder the collector cannot see (the caller's `Rc`): the target it holds is kept
    #[test]
    fn shared_proxy_handler_is_not_traced_through() {
        struct H { target: Object }
        impl port::ProxyHandler for H { fn trace(&self, t: &mut gcmodule::Tracer) { self.target.trace(t) } }
        let target = Object::new();
        let h = Rc::new(H { target: target.clone() });
        let p = port::Proxy::new(&target, h.clone());
        target.set(&k("p"), p.to_value()).unwrap(); // target → proxy → handler → target
        drop((target, p));
        assert_eq!(collect(), 0);
        assert!(h.target.get(&k("p")).unwrap().strict_eq(&h.target.get(&k("p")).unwrap()));
        // the proxy as the handler's one holder: traced, and the cycle is freed
        let target = Object::new();
        let p = port::Proxy::new(&target, Rc::new(H { target: target.clone() }));
        target.set(&k("p"), p.to_value()).unwrap();
        drop((target, p));
        assert_eq!(collect(), 2); // the target and the proxy
    }
}
