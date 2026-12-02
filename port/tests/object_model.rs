//! JS's object model and Proxy, against what Node gives for the same JS. Runs natively and compiled to JS.
use port::{Descriptor, Object, PropertyKey, Proxy, ProxyHandler, Symbol, Thrown, Value};
use std::cell::RefCell;
use std::rc::Rc;

fn k(s: &str) -> PropertyKey { PropertyKey::str(s) }
fn num(n: f64) -> Value { Value::with_eq(n) }
fn names(ks: &[PropertyKey]) -> String { ks.iter().map(|k| k.as_str().unwrap_or_else(|| format!("Symbol({})", k.symbol().unwrap().description().unwrap_or_default()))).collect::<Vec<_>>().join(" ") }

// const o = { b: 1, 2: "two", a: 2, [s]: 3, 1: "one" }; Reflect.ownKeys(o) → 1 2 b a Symbol(s); Object.keys(o) → 1 2 b a
#[test]
fn own_keys_order() {
    let s = Symbol::new(Some("s"));
    let o = Object::new();
    o.set(&k("b"), num(1.0)).unwrap();
    o.set(&k("2"), num(2.0)).unwrap();
    o.set(&k("a"), num(2.0)).unwrap();
    o.set(&PropertyKey::sym(&s), num(3.0)).unwrap();
    o.set(&k("1"), num(1.0)).unwrap();
    assert_eq!(names(&o.own_keys().unwrap()), "1 2 b a Symbol(s)");
    assert_eq!(names(&o.keys().unwrap()), "1 2 b a");
}

// const a = [1, 2, 3]; a[5] = 6; a.length → 6, ownKeys 0 1 2 5 length; a.length = 2 → 2, 4 in a false, keys 0 1 length
#[test]
fn array_length() {
    let a = Object::new_array();
    for (i, v) in [1.0, 2.0, 3.0].into_iter().enumerate() { a.set(&PropertyKey::index(i as u32), num(v)).unwrap(); }
    a.set(&k("5"), num(6.0)).unwrap();
    assert_eq!(a.get(&k("length")).unwrap().to_number(), 6.0);
    assert_eq!(names(&a.own_keys().unwrap()), "0 1 2 5 length");
    a.set(&k("length"), num(2.0)).unwrap();
    assert_eq!((a.get(&k("length")).unwrap().to_number(), a.has(&k("4")).unwrap()), (2.0, false));
    assert_eq!(names(&a.own_keys().unwrap()), "0 1 length");
    assert!(a.is_array() && !Object::new().is_array());
}

// const base = { x: 1 }; const d = Object.create(base); d.y = 2; d.x → 1, "x" in d → true, Object.keys(d) → y, proto === base
#[test]
fn prototypes() {
    let base = Object::new();
    base.set(&k("x"), num(1.0)).unwrap();
    let d = Object::create(Some(&base));
    d.set(&k("y"), num(2.0)).unwrap();
    assert_eq!(d.get(&k("x")).unwrap().to_number(), 1.0);
    assert!(d.has(&k("x")).unwrap());
    assert_eq!(names(&d.keys().unwrap()), "y");
    assert!(d.get_prototype_of().unwrap().unwrap().same(&base));
    // Object.create(null): no prototype
    let n = Object::create(None);
    assert!(n.get_prototype_of().unwrap().is_none());
}

// const u = { z: undefined }; "z" in u → true, u.z → undefined, delete u.z → true, "z" in u → false
#[test]
fn presence_apart_from_undefined() {
    let u = Object::new();
    u.set(&k("z"), Value::undefined()).unwrap();
    assert!(u.has(&k("z")).unwrap() && u.get(&k("z")).unwrap().is_undefined());
    assert!(u.delete(&k("z")).unwrap());
    assert!(!u.has(&k("z")).unwrap());
}

// Object.getOwnPropertyDescriptor({ q: 5 }, "q") → {"value":5,"writable":true,"enumerable":true,"configurable":true}
#[test]
fn descriptors() {
    let o = Object::new();
    o.set(&k("q"), num(5.0)).unwrap();
    let d = o.get_own_property_descriptor(&k("q")).unwrap().unwrap();
    assert_eq!((d.value.unwrap().to_number(), d.writable, d.enumerable, d.configurable), (5.0, Some(true), Some(true), Some(true)));
    assert!(o.get_own_property_descriptor(&k("nope")).unwrap().is_none());
    assert!(o.define_property(&k("r"), Descriptor::data(num(7.0))).unwrap());
    assert_eq!(o.get(&k("r")).unwrap().to_number(), 7.0);
}

/// logs every trap it sees and forwards (the default methods are Reflect's)
struct Logger(Rc<RefCell<Vec<String>>>);
impl ProxyHandler for Logger {
    fn get(&self, t: &Object, key: &PropertyKey, r: &Value) -> Result<Value, Thrown> { self.0.borrow_mut().push(format!("get {}", key.as_str().unwrap())); t.get_with(key, r) }
    fn has(&self, t: &Object, key: &PropertyKey) -> Result<bool, Thrown> { self.0.borrow_mut().push(format!("has {}", key.as_str().unwrap())); t.has(key) }
    fn own_keys(&self, t: &Object) -> Result<Vec<PropertyKey>, Thrown> { self.0.borrow_mut().push("ownKeys".into()); t.own_keys() }
    fn set(&self, t: &Object, key: &PropertyKey, v: Value, r: &Value) -> Result<bool, Thrown> { self.0.borrow_mut().push(format!("set {}", key.as_str().unwrap())); t.set_with(key, v, r) }
}

// new Proxy([], { get, has, ownKeys, set (each logs, then Reflect) }): p[0]; "x" in p; Reflect.ownKeys(p); p.y = 1
//   →  Array.isArray(p) true; get 0, has x, ownKeys, set y
#[test]
fn proxy_traps() {
    let log = Rc::new(RefCell::new(vec![]));
    let p = Proxy::new(&Object::new_array(), Rc::new(Logger(log.clone())));
    p.get(&k("0")).unwrap();
    p.has(&k("x")).unwrap();
    p.own_keys().unwrap();
    p.set(&k("y"), num(1.0)).unwrap();
    assert!(p.is_array());
    assert_eq!(log.borrow().join(", "), "get 0, has x, ownKeys, set y");
}

/// a trap that throws: the error comes back as itself
struct Thrower(Thrown);
impl ProxyHandler for Thrower {
    fn get(&self, _: &Object, _: &PropertyKey, _: &Value) -> Result<Value, Thrown> { Err(self.0.clone()) }
}
#[test]
fn trap_errors() {
    let e = Thrown::new(String::from("no"));
    let p = Proxy::new(&Object::new(), Rc::new(Thrower(e.clone())));
    assert!(p.get(&k("a")).unwrap_err().same(&e));
}

/// objects inside objects: values, and identity
#[test]
fn nested_objects() {
    let inner = Object::new();
    inner.set(&k("n"), num(1.0)).unwrap();
    let outer = Object::new();
    outer.set(&k("inner"), inner.to_value()).unwrap();
    let back = Object::from_value(&outer.get(&k("inner")).unwrap()).unwrap();
    assert!(back.same(&inner) && back.get(&k("n")).unwrap().to_number() == 1.0);
}

// JSON.stringify({b:1,a:[1,"x",null,true,{c:undefined}],s:"q\"\n"}) → {"b":1,"a":[1,"x",null,true,{}],"s":"q\"\n"}
// JSON.stringify(JSON.parse('{"x":[1,2.5,-3e2,"A"],"n":null}')) → {"x":[1,2.5,-300,"A"],"n":null}
// JSON.stringify(undefined) → undefined
#[test]
fn json() {
    let a = Object::new_array();
    for (i, v) in [num(1.0), Value::with_eq(String::from("x")), Value::null(), Value::with_eq(true)].into_iter().enumerate() { a.set(&PropertyKey::index(i as u32), v).unwrap(); }
    let c = Object::new();
    c.set(&k("c"), Value::undefined()).unwrap();
    a.set(&PropertyKey::index(4), c.to_value()).unwrap();
    let o = Object::new();
    o.set(&k("b"), num(1.0)).unwrap();
    o.set(&k("a"), a.to_value()).unwrap();
    o.set(&k("s"), Value::with_eq(String::from("q\"\n"))).unwrap();
    assert_eq!(port::json::stringify(&o.to_value()).unwrap().unwrap(), r#"{"b":1,"a":[1,"x",null,true,{}],"s":"q\"\n"}"#);
    let p = port::json::parse(r#"{"x":[1,2.5,-3e2,"A"],"n":null}"#).unwrap();
    assert_eq!(port::json::stringify(&p).unwrap().unwrap(), r#"{"x":[1,2.5,-300,"A"],"n":null}"#);
    assert!(port::json::stringify(&Value::undefined()).unwrap().is_none());
}

/// a function value: callable from Rust, and (on the web) a real JS function
#[test]
fn function_values() {
    let f = Value::function(port::Func::from_rc(Rc::new(|_this: &Value, args: &[Value]| Ok(num(args[0].to_number() * 2.0)))));
    assert!(f.is_function() && !num(1.0).is_function());
    assert_eq!(f.call(&Value::undefined(), &[num(21.0)]).unwrap().to_number(), 42.0);
    assert!(num(1.0).call(&Value::undefined(), &[]).is_err());
    assert!(Value::null().is_null() && !Value::null().truthy() && Value::null().strict_eq(&Value::null()));
}

// const o = { s: "a", n: 1, b: true, u: undefined, z: null, o: {} }; typeof o.s / o.n / o.b / o.u / o.z / o.o →
// "string" "number" "boolean" "undefined" "object" "object"; typeof (() => 0) → "function". Read back from an object
// (on the web a JS string or number, there), the answers are the same.
#[test]
fn type_of_and_strings() {
    let o = Object::new();
    let vals = [Value::with_eq(String::from("a")), num(1.0), Value::with_eq(true), Value::undefined(), Value::null(), Object::new().to_value()];
    let names = ["s", "n", "b", "u", "z", "o"];
    for (n, v) in names.iter().zip(vals.iter()) { o.set(&k(n), v.clone()).unwrap(); }
    let types: Vec<&str> = vals.iter().map(|v| v.type_of()).collect();
    let read: Vec<&str> = names.iter().map(|n| o.get(&k(n)).unwrap().type_of()).collect();
    assert_eq!(types, ["string", "number", "boolean", "undefined", "object", "object"]);
    assert_eq!(read, types);
    let f = Value::function(port::Func::from_rc(Rc::new(|_: &Value, _: &[Value]| Ok(num(0.0)))));
    assert_eq!(f.type_of(), "function");
    assert_eq!(o.get(&k("s")).unwrap().as_string().as_deref(), Some("a"));
    assert_eq!(Value::with_eq("b").as_string().as_deref(), Some("b"));
    assert_eq!(o.get(&k("n")).unwrap().as_string(), None);
}

// const a = Symbol("x"), b = Symbol("x"); a === a → true, a === b → false, "k" === "k" → true, a === "x" → false
#[test]
fn key_equality() {
    let (a, b) = (Symbol::new(Some("x")), Symbol::new(Some("x")));
    assert!(PropertyKey::sym(&a) == PropertyKey::sym(&a.clone()));
    assert!(PropertyKey::sym(&a) != PropertyKey::sym(&b));
    assert!(k("k") == k("k") && k("k") != k("j"));
    assert!(PropertyKey::sym(&a) != k("x"));
}

// === between primitives made on either side: const o = {}; o.k = "one"; o.k === "one" → true; 1 === 1.0 → true;
// NaN === NaN → false; Object.is(NaN, NaN) → true; true === true → true; "1" === 1 → false; ({}) === ({}) → false
#[test]
fn strict_eq_of_primitives() {
    let o = Object::new();
    o.set(&k("k"), Value::with_eq("one".to_string())).unwrap();
    o.set(&k("n"), Value::with_eq(1u32)).unwrap();
    o.set(&k("b"), Value::with_eq(true)).unwrap();
    let (s, n, b) = (o.get(&k("k")).unwrap(), o.get(&k("n")).unwrap(), o.get(&k("b")).unwrap());
    assert!(s.strict_eq(&Value::with_eq("one".to_string())) && Value::with_eq("one".to_string()).strict_eq(&s));
    assert!(!s.strict_eq(&Value::with_eq("two".to_string())));
    assert!(n.strict_eq(&num(1.0)), "stored u32 === 1.0");
    assert!(Value::with_eq(1u32).strict_eq(&num(1.0)), "u32 === 1.0");
    assert!(num(1.0).object_is(&n), "Object.is(1.0, stored u32)");
    assert!(!num(f64::NAN).strict_eq(&num(f64::NAN)) && num(f64::NAN).object_is(&num(f64::NAN)));
    assert!(b.strict_eq(&Value::with_eq(true)) && !b.strict_eq(&Value::with_eq(false)));
    assert!(!Value::with_eq("1".to_string()).strict_eq(&num(1.0)));
    assert!(!Object::new().to_value().strict_eq(&Object::new().to_value()));
}

// JSON.stringify(v, null, space): JS's layout on both targets (an entry per line, `": "`, `{}` and `[]` when empty,
// an object whose properties are all left out `{}`); `space` a number of spaces (at most 10) or a string
#[test]
fn json_stringify_space() {
    use port::json::{parse, stringify_with};
    let v = parse(r#"{"a":"b","n":[1,{},[]],"o":{},"e":[{"x":null}]}"#).unwrap();
    assert_eq!(stringify_with(&v, 2).unwrap().unwrap(), "{\n  \"a\": \"b\",\n  \"n\": [\n    1,\n    {},\n    []\n  ],\n  \"o\": {},\n  \"e\": [\n    {\n      \"x\": null\n    }\n  ]\n}");
    assert_eq!(stringify_with(&v, "\t").unwrap().unwrap(), "{\n\t\"a\": \"b\",\n\t\"n\": [\n\t\t1,\n\t\t{},\n\t\t[]\n\t],\n\t\"o\": {},\n\t\"e\": [\n\t\t{\n\t\t\t\"x\": null\n\t\t}\n\t]\n}");
    assert_eq!(stringify_with(&v, 0).unwrap(), port::json::stringify(&v).unwrap());
    let flat = parse(r#"{"k":[1]}"#).unwrap();
    assert_eq!(stringify_with(&flat, 20).unwrap().unwrap(), format!("{{\n{0}\"k\": [\n{0}{0}1\n{0}]\n}}", " ".repeat(10)));
    assert_eq!(stringify_with(&flat, "abcdefghijklmn").unwrap().unwrap(), "{\nabcdefghij\"k\": [\nabcdefghijabcdefghij1\nabcdefghij]\n}");
    // left out: undefined in an object, null in an array
    let o = Object::new();
    o.set(&PropertyKey::str("u"), Value::undefined()).unwrap();
    assert_eq!(stringify_with(&o.to_value(), 2).unwrap().unwrap(), "{}");
    let a = Object::new_array();
    a.set(&PropertyKey::index(0), Value::undefined()).unwrap();
    assert_eq!(stringify_with(&a.to_value(), 2).unwrap().unwrap(), "[\n  null\n]");
    assert_eq!(stringify_with(&Value::with_eq(5.0), 2).unwrap().unwrap(), "5");
}
