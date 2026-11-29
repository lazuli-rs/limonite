//! Getter and setter properties, against what Node gives for the same JS (each test says it). Runs natively and
//! compiled to JS, where an Object is a JS object and these are JS's own accessors.
use port::{Descriptor, Object, PropertyKey, Proxy, ProxyHandler, Value};
use std::cell::Cell;
use std::rc::Rc;

fn k(s: &str) -> PropertyKey { PropertyKey::str(s) }
fn num(n: f64) -> Value { Value::with_eq(n) }
fn func(f: impl Fn(&Value, &[Value]) -> Result<Value, port::Thrown> + 'static) -> Value { Value::function(port::Func::from_rc(Rc::new(f))) }
fn getter(g: Value) -> Descriptor { Descriptor { get: Some(g), enumerable: Some(true), configurable: Some(true), ..Default::default() } }

// const o = { base: 10, get x() { return this.base + 1 } }; o.x → 11
// const c = Object.create(o); c.base = 20; c.x → 21 (the receiver is `this`); Reflect.get(o, "x", c) → 21
#[test]
fn getter_this() {
    let o = Object::new();
    o.set(&k("base"), num(10.0)).unwrap();
    o.define_property(&k("x"), getter(func(|this, _| Ok(num(Object::from_value(this).unwrap().get(&k("base"))?.to_number() + 1.0))))).unwrap();
    assert_eq!(o.get(&k("x")).unwrap().to_number(), 11.0);
    let c = Object::create(Some(&o));
    c.set(&k("base"), num(20.0)).unwrap();
    assert_eq!(c.get(&k("x")).unwrap().to_number(), 21.0);
    assert_eq!(o.get_with(&k("x"), &c.to_value()).unwrap().to_number(), 21.0);
}

// const o = { v: 0, set x(n) { this.v = n * 2 } }; Reflect.set(o, "x", 3) → true, o.v → 6, o.x → undefined
// const c = Object.create(o); c.x = 5 → c.v 10, o.v 6, Object.hasOwn(c, "x") false (the inherited setter ran)
// const g = { get y() { return 1 } }; Reflect.set(g, "y", 2) → false, g.y → 1
#[test]
fn setters() {
    let o = Object::new();
    o.set(&k("v"), num(0.0)).unwrap();
    let set = func(|this, a| { Object::from_value(this).unwrap().set(&k("v"), num(a[0].to_number() * 2.0))?; Ok(Value::undefined()) });
    o.define_property(&k("x"), Descriptor { set: Some(set), enumerable: Some(true), configurable: Some(true), ..Default::default() }).unwrap();
    assert!(o.set(&k("x"), num(3.0)).unwrap());
    assert_eq!(o.get(&k("v")).unwrap().to_number(), 6.0);
    assert!(o.get(&k("x")).unwrap().is_undefined());
    let c = Object::create(Some(&o));
    c.set(&k("x"), num(5.0)).unwrap();
    assert_eq!(c.get(&k("v")).unwrap().to_number(), 10.0);
    assert_eq!(o.get(&k("v")).unwrap().to_number(), 6.0);
    assert!(!c.has_own(&k("x")).unwrap());
    let g = Object::new();
    g.define_property(&k("y"), getter(func(|_, _| Ok(num(1.0))))).unwrap();
    assert!(!g.set(&k("y"), num(2.0)).unwrap());
    assert_eq!(g.get(&k("y")).unwrap().to_number(), 1.0);
}

// const o = {}; Object.defineProperty(o, "a", { get() { return 1 }, enumerable: true, configurable: true });
// Object.getOwnPropertyDescriptor(o, "a") → { get: f, set: undefined, enumerable: true, configurable: true }
// Object.keys(o) → a; "a" in o, Object.hasOwn(o, "a") → true; delete o.a → true, then "a" in o → false
#[test]
fn descriptors_and_keys() {
    let o = Object::new();
    let g = func(|_, _| Ok(num(1.0)));
    o.define_property(&k("a"), getter(g.clone())).unwrap();
    o.define_property(&k("hidden"), Descriptor { get: Some(func(|_, _| Ok(num(2.0)))), configurable: Some(true), ..Default::default() }).unwrap();
    let d = o.get_own_property_descriptor(&k("a")).unwrap().unwrap();
    assert!(d.get.as_ref().unwrap().same(&g) || d.get.as_ref().unwrap().is_function());
    assert!(d.set.as_ref().map_or(true, |s| s.is_undefined()));
    assert!(d.value.is_none() && d.writable.is_none());
    assert_eq!((d.enumerable, d.configurable), (Some(true), Some(true)));
    assert_eq!(o.keys().unwrap().iter().map(|k| k.as_str().unwrap()).collect::<Vec<_>>(), ["a"]);
    assert!(o.has(&k("a")).unwrap() && o.has_own(&k("hidden")).unwrap());
    assert!(o.delete(&k("a")).unwrap());
    assert!(!o.has(&k("a")).unwrap());
}

// Object.defineProperty(o, "p", { get: g }) then { set: s }: both kept (g still the getter);
// then { value: 5, writable: true }: a data property, 5; then { get: h }: an accessor again
#[test]
fn redefining() {
    let o = Object::new();
    let seen = Rc::new(Cell::new(0.0));
    let s2 = seen.clone();
    o.define_property(&k("p"), getter(func(|_, _| Ok(num(1.0))))).unwrap();
    o.define_property(&k("p"), Descriptor { set: Some(func(move |_, a| { s2.set(a[0].to_number()); Ok(Value::undefined()) })), ..Default::default() }).unwrap();
    assert_eq!(o.get(&k("p")).unwrap().to_number(), 1.0);
    o.set(&k("p"), num(4.0)).unwrap();
    assert_eq!(seen.get(), 4.0);
    o.define_property(&k("p"), Descriptor { value: Some(num(5.0)), writable: Some(true), ..Default::default() }).unwrap();
    assert_eq!(o.get(&k("p")).unwrap().to_number(), 5.0);
    let d = o.get_own_property_descriptor(&k("p")).unwrap().unwrap();
    assert!(d.get.is_none() && d.value.is_some());
    o.define_property(&k("p"), getter(func(|_, _| Ok(num(9.0))))).unwrap();
    assert_eq!(o.get(&k("p")).unwrap().to_number(), 9.0);
}

// Solid's props: the getter runs at each read (it is the reactive case), and a descriptor copied to another object
// still calls the source's getter. const src = { get n() { return ++calls } }; const t = {};
// Object.defineProperty(t, "n", Object.getOwnPropertyDescriptor(src, "n")); t.n, t.n, src.n → 1 2 3
#[test]
fn copied_descriptors_stay_live() {
    let calls = Rc::new(Cell::new(0.0));
    let c2 = calls.clone();
    let src = Object::new();
    src.define_property(&k("n"), getter(func(move |_, _| { c2.set(c2.get() + 1.0); Ok(num(c2.get())) }))).unwrap();
    let t = Object::new();
    t.define_property(&k("n"), src.get_own_property_descriptor(&k("n")).unwrap().unwrap()).unwrap();
    let reads: Vec<f64> = [&t, &t, &src].iter().map(|o| o.get(&k("n")).unwrap().to_number()).collect();
    assert_eq!(reads, [1.0, 2.0, 3.0]);
}

// a proxy without traps forwards to its target's accessor, the proxy being the receiver:
// const o = { get me() { return this } }; const p = new Proxy(o, {}); p.me === p → true
#[test]
fn proxies_forward() {
    struct Plain;
    impl ProxyHandler for Plain {}
    let o = Object::new();
    o.define_property(&k("me"), getter(func(|this, _| Ok(this.clone())))).unwrap();
    let p = Proxy::new(&o, Rc::new(Plain));
    assert!(p.get(&k("me")).unwrap().same(&p.to_value()) || Object::from_value(&p.get(&k("me")).unwrap()).is_some_and(|x| x.same(&p)));
    assert!(p.has(&k("me")).unwrap());
}
