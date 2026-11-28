//! `JSON.stringify` and `JSON.parse` over `Value`s and `Object`s: JS's own on the web; natively the same rules (own
//! enumerable string keys in order; `undefined` and functions left out of objects and `null` in arrays; non-finite
//! numbers as `null`).
use crate::obj::Value;
#[cfg_attr(limonite, allow(unused_imports))] // (the native implementation's; the web uses JS's JSON)
use crate::object::{Object, PropertyKey};
#[cfg_attr(limonite, allow(unused_imports))]
use crate::thrown::{Thrown, TypeError};

type R<T> = Result<T, Thrown>;

/// `JSON.stringify(v)`: `None` where JS gives `undefined` (for `undefined` or a function)
pub fn stringify(v: &Value) -> R<Option<String>> { imp::stringify(v) }
/// `JSON.parse(text)`: a `SyntaxError` (as a `TypeError` natively) for bad JSON
pub fn parse(text: &str) -> R<Value> { imp::parse(text) }

#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use super::*;
    use crate::js::{thrown_from_js, value_from_js, value_to_js, Js};
    unsafe extern "C" {
        #[link_name = "js:= (() => { try { const s = JSON.stringify($0); return s === undefined ? { u: 1 } : { s }; } catch (e) { return ((b) => ((globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet()).add(b), b))({ \"@port/throw\": e }); } })()"]
        fn stringify_(v: Js) -> Js;
        #[link_name = "js:= (() => { try { return JSON.parse($0); } catch (e) { return ((b) => ((globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet()).add(b), b))({ \"@port/throw\": e }); } })()"]
        fn parse_(t: Js) -> Js;
        #[link_name = "js:= $0 !== null && typeof $0 === \"object\" && (globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet()).has($0)"] fn threw(r: Js) -> bool;
        #[link_name = "js:= $0[\"@port/throw\"]"] fn thrown(r: Js) -> Js;
        #[link_name = "js:= \"u\" in $0"] fn is_undef(r: Js) -> bool;
        #[link_name = "js:= $0.s"] fn text_of(r: Js) -> String;
    }
    pub fn stringify(v: &Value) -> R<Option<String>> {
        let r = unsafe { stringify_(value_to_js(v)) };
        if unsafe { threw(r) } { return Err(thrown_from_js(unsafe { thrown(r) })) }
        Ok(if unsafe { is_undef(r) } { None } else { Some(unsafe { text_of(r) }) })
    }
    pub fn parse(text: &str) -> R<Value> {
        let r = unsafe { parse_(crate::js::text(text)) };
        if unsafe { threw(r) } { return Err(thrown_from_js(unsafe { thrown(r) })) }
        Ok(value_from_js(r))
    }
}

#[cfg(not(limonite))]
mod imp {
    use super::*;
    fn quote(s: &str, o: &mut String) {
        o.push('"');
        for c in s.chars() {
            match c {
                '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), '\r' => o.push_str("\\r"), '\t' => o.push_str("\\t"),
                '\u{8}' => o.push_str("\\b"), '\u{c}' => o.push_str("\\f"),
                c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                c => o.push(c),
            }
        }
        o.push('"');
    }
    fn num(n: f64) -> String {
        if !n.is_finite() { return "null".into() }
        if n == n.trunc() && n.abs() < 1e21 { return format!("{}", n as i128) }
        format!("{n}")
    }
    /// `None`: left out (undefined, a function)
    fn write(v: &Value, o: &mut String) -> R<bool> {
        if v.is_undefined() || v.is_function() { return Ok(false) }
        if v.is_null() { o.push_str("null"); return Ok(true) }
        if v.is::<bool>() { o.push_str(if v.get::<bool>() { "true" } else { "false" }); return Ok(true) }
        if v.is::<String>() { quote(&v.get::<String>(), o); return Ok(true) }
        if v.is::<&'static str>() { quote(v.get::<&'static str>(), o); return Ok(true) }
        let n = v.to_number();
        if !n.is_nan() || v.is::<f64>() || v.is::<f32>() { o.push_str(&num(n)); return Ok(true) }
        let Some(obj) = Object::from_value(v) else { return Err(Thrown::new(TypeError("JSON.stringify: a value it cannot write".into()))) };
        if obj.is_array() {
            o.push('[');
            let len = obj.get(&PropertyKey::str("length"))?.to_number() as u32;
            for i in 0..len {
                if i > 0 { o.push(',') }
                if !write(&obj.get(&PropertyKey::index(i))?, o)? { o.push_str("null") }
            }
            o.push(']');
        } else {
            o.push('{');
            let mut first = true;
            for k in obj.keys()? {
                let mut part = String::new();
                if write(&obj.get(&k)?, &mut part)? {
                    if !first { o.push(',') }
                    first = false;
                    quote(&k.as_str().unwrap_or_default(), o);
                    o.push(':');
                    o.push_str(&part);
                }
            }
            o.push('}');
        }
        Ok(true)
    }
    pub fn stringify(v: &Value) -> R<Option<String>> { let mut o = String::new(); Ok(if write(v, &mut o)? { Some(o) } else { None }) }

    struct P<'a> { s: &'a [u8], i: usize }
    fn err(m: &str) -> Thrown { Thrown::new(TypeError(format!("JSON.parse: {m}"))) }
    impl P<'_> {
        fn ws(&mut self) { while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\n' | b'\r' | b'\t') { self.i += 1 } }
        fn lit(&mut self, w: &str) -> bool { if self.s[self.i..].starts_with(w.as_bytes()) { self.i += w.len(); true } else { false } }
        fn value(&mut self) -> R<Value> {
            self.ws();
            let Some(&c) = self.s.get(self.i) else { return Err(err("unexpected end")) };
            match c {
                b'{' => {
                    self.i += 1;
                    let o = Object::new();
                    self.ws();
                    if self.s.get(self.i) == Some(&b'}') { self.i += 1; return Ok(o.to_value()) }
                    loop {
                        self.ws();
                        let k = self.string()?;
                        self.ws();
                        if self.s.get(self.i) != Some(&b':') { return Err(err("expected ':'")) }
                        self.i += 1;
                        let v = self.value()?;
                        o.set(&PropertyKey::str(&k), v)?;
                        self.ws();
                        match self.s.get(self.i) { Some(b',') => self.i += 1, Some(b'}') => { self.i += 1; return Ok(o.to_value()) } _ => return Err(err("expected ',' or '}'")) }
                    }
                }
                b'[' => {
                    self.i += 1;
                    let a = Object::new_array();
                    let mut n = 0;
                    self.ws();
                    if self.s.get(self.i) == Some(&b']') { self.i += 1; return Ok(a.to_value()) }
                    loop {
                        let v = self.value()?;
                        a.set(&PropertyKey::index(n), v)?;
                        n += 1;
                        self.ws();
                        match self.s.get(self.i) { Some(b',') => self.i += 1, Some(b']') => { self.i += 1; return Ok(a.to_value()) } _ => return Err(err("expected ',' or ']'")) }
                    }
                }
                b'"' => Ok(Value::with_eq(self.string()?)),
                b't' if self.lit("true") => Ok(Value::with_eq(true)),
                b'f' if self.lit("false") => Ok(Value::with_eq(false)),
                b'n' if self.lit("null") => Ok(Value::null()),
                _ => {
                    let st = self.i;
                    while self.i < self.s.len() && matches!(self.s[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') { self.i += 1 }
                    let t = std::str::from_utf8(&self.s[st..self.i]).unwrap();
                    t.parse::<f64>().map(Value::with_eq).map_err(|_| err("bad number"))
                }
            }
        }
        fn string(&mut self) -> R<String> {
            if self.s.get(self.i) != Some(&b'"') { return Err(err("expected a string")) }
            self.i += 1;
            let mut out: Vec<u16> = vec![];
            loop {
                let Some(&c) = self.s.get(self.i) else { return Err(err("unterminated string")) };
                self.i += 1;
                match c {
                    b'"' => return Ok(String::from_utf16_lossy(&out)),
                    b'\\' => {
                        let e = *self.s.get(self.i).ok_or_else(|| err("bad escape"))?;
                        self.i += 1;
                        match e {
                            b'"' => out.push('"' as u16), b'\\' => out.push('\\' as u16), b'/' => out.push('/' as u16),
                            b'n' => out.push(10), b'r' => out.push(13), b't' => out.push(9), b'b' => out.push(8), b'f' => out.push(12),
                            b'u' => {
                                let h = std::str::from_utf8(self.s.get(self.i..self.i + 4).ok_or_else(|| err("bad \\u"))?).unwrap();
                                out.push(u16::from_str_radix(h, 16).map_err(|_| err("bad \\u"))?);
                                self.i += 4;
                            }
                            _ => return Err(err("bad escape")),
                        }
                    }
                    _ => {
                        // a UTF-8 sequence: copy the character whole
                        let st = self.i - 1;
                        let len = match c { 0..=0x7f => 1, 0xc0..=0xdf => 2, 0xe0..=0xef => 3, _ => 4 };
                        self.i = st + len;
                        let ch = std::str::from_utf8(&self.s[st..self.i]).map_err(|_| err("bad UTF-8"))?;
                        out.extend(ch.encode_utf16());
                    }
                }
            }
        }
    }
    pub fn parse(text: &str) -> R<Value> {
        let mut p = P { s: text.as_bytes(), i: 0 };
        let v = p.value()?;
        p.ws();
        if p.i != p.s.len() { return Err(err("unexpected text after the value")) }
        Ok(v)
    }
}
