//! JS objects and collections, against what Node gives for the same JS. Runs natively and compiled to JS.
use port::{Array, Obj, Set, Slot, Value};
use std::cell::Cell;

// const s = new Set([1,2,3]); for (const v of s) { out.push(v); if (v === 1) { s.delete(2); s.add(4); }
//   if (v === 4) { s.delete(1); s.add(1); } }   →  1 3 4 1, size 3
#[test]
fn set_live_iteration() {
    let s: Set<i32> = Set::new();
    for v in [1, 2, 3] { s.add(v) }
    let mut out = vec![];
    s.for_each(|v| { out.push(v); if v == 1 { s.delete(&2); s.add(4); } if v == 4 { s.delete(&1); s.add(1); } });
    assert_eq!(out, [1, 3, 4, 1]);
    assert_eq!(s.size(), 3);
}

// for (const v of c) { o2.push(v); if (v === 1) { c.clear(); c.add(9); } }   →  1 9
#[test]
fn set_clear_during_iteration() {
    let c: Set<i32> = Set::new();
    for v in [1, 2, 3] { c.add(v) }
    let mut out = vec![];
    c.for_each(|v| { out.push(v); if v == 1 { c.clear(); c.add(9); } });
    assert_eq!(out, [1, 9]);
}

// new Set([0, NaN]).has(-0), .has(NaN)   →  true true
#[test]
fn same_value_zero() {
    let k: Set<f64> = Set::new();
    k.add(0.0);
    k.add(f64::NAN);
    assert!(k.has(&-0.0) && k.has(&f64::NAN));
}

// const a = []; a[3] = "x";  a.length 4, a[0] undefined, a[3] "x"; a.length = 1; a[3] undefined
#[test]
fn array_holes() {
    let a: Array<String> = Array::new();
    a.set(3, "x".into());
    assert_eq!((a.len(), a.get(0), a.get(3)), (4, None, Some("x".to_string())));
    a.set_length(1);
    assert_eq!((a.len(), a.get(3)), (1, None));
}

/// a JS object with fields assigned while others hold it, compared by identity, kept in a Set by identity
struct Node { n: Cell<u32>, next: Slot<Option<Obj<Node>>> }
impl port::WeakKeyed for Node {}
#[cfg(not(limonite))]
impl port::Trace for Node {
    fn trace(&self, t: &mut gcmodule::Tracer) { self.next.trace(t) }
    fn is_type_tracked() -> bool { true }
}

#[test]
fn objects_by_identity() {
    let a = Obj::new(Node { n: Cell::new(1), next: Slot::new(None) });
    let b = Obj::new(Node { n: Cell::new(1), next: Slot::new(None) });
    let a2 = a.clone();
    a2.n.set(5);
    assert_eq!(a.n.get(), 5);
    assert!(a.same(&a2) && !a.same(&b));
    let s: Set<Obj<Node>> = Set::new();
    s.add(a.clone());
    s.add(a2.clone());
    s.add(b.clone());
    assert_eq!(s.size(), 2);
    a.next.set(Some(b.clone()));
    assert!(a.next.get().unwrap().same(&b));
}

/// two objects pointing at each other, then dropped: freed (natively by the cycle collector; on the web by JS's)
#[test]
fn cycles_are_freed() {
    {
        let a = Obj::new(Node { n: Cell::new(1), next: Slot::new(None) });
        let b = Obj::new(Node { n: Cell::new(2), next: Slot::new(Some(a.clone())) });
        a.next.set(Some(b));
    }
    #[cfg(not(limonite))]
    assert_eq!(port::collect(), 2);
}

#[test]
fn values_of_any_type() {
    let v = Value::new(String::from("text"));
    let w = v.clone();
    assert_eq!(w.get::<String>(), "text");
    assert!(Value::new(3u32).is::<u32>());
}

// const m = new Map([["a", 1], ["b", 2]]); m.set("a", 3); m.delete("b"); m.set("b", 4); [...m]  →  a:3 b:4
#[test]
fn map_order() {
    let m: port::Map<i32, i32> = port::Map::new();
    m.set(1, 1); m.set(2, 2); m.set(1, 3); m.delete(&2); m.set(2, 4);
    let mut out = vec![];
    m.for_each(|k, v| out.push((k, v)));
    assert_eq!(out, [(1, 3), (2, 4)]);
    assert_eq!((m.get(&1), m.get(&5), m.size()), (Some(3), None, 2));
}

/// `===`: numbers and strings by value, objects by identity, other values only to themselves
#[test]
fn strict_equality() {
    assert!(Value::with_eq(1u32).strict_eq(&Value::with_eq(1u32)));
    assert!(!Value::with_eq(1u32).strict_eq(&Value::with_eq(2u32)));
    assert!(Value::with_eq(String::from("a")).strict_eq(&Value::with_eq(String::from("a"))));
    assert!(!Value::with_eq(f64::NAN).strict_eq(&Value::with_eq(f64::NAN)));
    let a = Obj::new(Node { n: Cell::new(1), next: Slot::new(None) });
    let b = Obj::new(Node { n: Cell::new(1), next: Slot::new(None) });
    assert!(Value::with_eq(a.clone()).strict_eq(&Value::with_eq(a)) && !Value::with_eq(b.clone()).strict_eq(&Value::with_eq(Obj::new(Node { n: Cell::new(1), next: Slot::new(None) }))));
    let f = Value::new(std::rc::Rc::new(|| 1));
    assert!(f.strict_eq(&f.clone()) && !f.strict_eq(&Value::new(std::rc::Rc::new(|| 1))));
    let _ = b;
}

// const a = [1,2,3,2]; a.indexOf(2), a.lastIndexOf(2), a.includes(5), a.splice(1, 2, 9, 8, 7), a
//   →  1 3 false [2,3] [1,9,8,7,2]
#[test]
fn array_methods() {
    let a: Array<i32> = Array::new();
    for v in [1, 2, 3, 2] { a.push(v) }
    assert_eq!((a.index_of(&2), a.last_index_of(&2), a.includes(&5)), (Some(1), Some(3), false));
    let removed = a.splice(1, 2, [9, 8, 7]);
    let all = |x: &Array<i32>| { let mut v = vec![]; x.for_each(|e| v.push(e)); v };
    assert_eq!((all(&removed), all(&a)), (vec![2, 3], vec![1, 9, 8, 7, 2]));
    let w: port::WeakSet<Obj<Node>> = port::WeakSet::new();
    let n = Obj::new(Node { n: Cell::new(1), next: Slot::new(None) });
    w.add(n.clone());
    assert!(w.has(&n) && w.delete(&n) && !w.has(&n));
}

/// undefined is a value; types are recorded on both targets; strings key by text
#[test]
fn undefined_types_and_string_keys() {
    let u = Value::undefined();
    assert!(u.is_undefined() && u.strict_eq(&Value::undefined()) && !Value::with_eq(0u32).is_undefined());
    assert!(Value::new(1u32).is::<u32>() && !Value::new(1u32).is::<i32>());
    let s: Set<String> = Set::new();
    s.add("a".into()); s.add(String::from("a")); s.add("b".into());
    assert_eq!(s.size(), 2);
    let mut seen = vec![];
    s.for_each(|x| seen.push(x));
    assert_eq!(seen, ["a", "b"]);
}

// new Set([1, 1.0, "a", "a", undefined, obj, obj, otherObj]).size  →  5 (1 and 1.0 are one key; objects by identity)
#[test]
fn values_as_keys() {
    let s: Set<Value> = Set::new();
    let o = Value::new(std::rc::Rc::new(1));
    for v in [Value::with_eq(1i32), Value::with_eq(1.0f64), Value::with_eq(String::from("a")), Value::with_eq(String::from("a")),
              Value::undefined(), o.clone(), o.clone(), Value::new(std::rc::Rc::new(1))] { s.add(v) }
    assert_eq!(s.size(), 5);
    let m: port::Map<Value, u32> = port::Map::new();
    m.set(Value::with_eq(String::from("k")), 1);
    assert_eq!(m.get(&Value::with_eq(String::from("k"))), Some(1));
    let mut n = 0;
    s.for_each(|v| if v.is::<i32>() { n += v.get::<i32>() });
    assert_eq!(n, 1);
}

// Object.is(-0, 0) → false, -0 === 0 → true; Object.is(NaN, NaN) → true, NaN === NaN → false; Object.is(1, 1) → true;
// Object.is("a", "a") → true
#[test]
fn object_is() {
    let n = |x: f64| Value::with_eq(x);
    assert!(!n(-0.0).object_is(&n(0.0)) && n(-0.0).strict_eq(&n(0.0)));
    assert!(n(f64::NAN).object_is(&n(f64::NAN)) && !n(f64::NAN).strict_eq(&n(f64::NAN)));
    assert!(n(1.0).object_is(&n(1.0)) && !n(1.0).object_is(&n(2.0)));
    assert!(Value::with_eq(String::from("a")).object_is(&Value::with_eq(String::from("a"))));
    assert!(Value::undefined().object_is(&Value::undefined()) && !Value::undefined().object_is(&Value::null()));
}

/// JS's number text and parsing, and a stable sort, the same on both targets
#[test]
fn numbers_and_sorting() {
    for (n, s) in [(3.0, "3"), (1.5, "1.5"), (-0.25, "-0.25"), (0.0, "0"), (1e21, "1e+21"), (1.5e-7, "1.5e-7"), (f64::NAN, "NaN"), (f64::NEG_INFINITY, "-Infinity")] {
        assert_eq!(port::number_to_string(n), s);
    }
    for (s, n) in [("12", 12.0), (" 1.5 ", 1.5), ("", 0.0), ("-Infinity", f64::NEG_INFINITY), ("1e3", 1000.0)] { assert_eq!(port::string_to_number(s), n) }
    assert!(port::string_to_number("abc").is_nan() && port::string_to_number("1x").is_nan());
    let mut v = vec![(3, 'a'), (1, 'b'), (3, 'c'), (2, 'd'), (1, 'e'), (0, 'f'), (2, 'g')];
    port::sort_by_key(&mut v, |e| e.0);
    assert_eq!(v, [(0, 'f'), (1, 'b'), (1, 'e'), (2, 'd'), (2, 'g'), (3, 'a'), (3, 'c')]);
    let mut big: Vec<u32> = (0..100).map(|i| (i * 37) % 100).collect();
    port::sort_by_key(&mut big, |x| *x);
    assert!(big.iter().enumerate().all(|(i, x)| *x == i as u32));
}

// const a = { v: null }, b = { v: null }; a === b, map.set(a, 1), map.set(b, 2)  →  false, two entries: objects are
// distinct whatever they hold. On the web an `Obj` of a one-field type from another crate (`Cell`, `Slot`, Lazuli's
// `ContextSymbol { description: Option<String> }`) is represented as the field, which has no identity of its own.
#[test]
fn identity_whatever_the_contents() {
    let (a, b) = (Obj::new(Cell::new(None::<u32>)), Obj::new(Cell::new(None::<u32>)));
    assert!(!a.same(&b) && a.same(&a.clone()) && a != b && a.addr() != b.addr());
    let m: port::Map<Obj<Cell<Option<u32>>>, u32> = port::Map::new();
    m.set(a.clone(), 1);
    m.set(b.clone(), 2);
    assert_eq!((m.size(), m.get(&a), m.get(&b)), (2, Some(1), Some(2)));
    a.set(Some(5));
    assert_eq!((a.get(), b.get()), (Some(5), None));
    let (c, d) = (Obj::new(Slot::new(None::<String>)), Obj::new(Slot::new(None::<String>)));
    assert!(!c.same(&d) && c.addr() != d.addr());
    c.set(Some("x".into()));
    assert_eq!((c.with(|v| v.clone()), d.with(|v| v.clone())), (Some("x".to_string()), None));
    let (e, f) = (Obj::new(7u32), Obj::new(7u32));
    assert!(!e.same(&f) && e.addr() != f.addr() && *e == 7);
    // Lazuli's unnamed contexts: Obj::new(ContextSymbol { description: None }) twice, a one-field struct of another
    // crate, which is represented as its `Option<String>`
    let (g, h) = (Obj::new(None::<String>), Obj::new(None::<String>));
    assert!(!g.same(&h) && g.addr() != h.addr() && g.is_none());
}
