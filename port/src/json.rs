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
pub fn stringify(v: &Value) -> R<Option<String>> { imp::stringify(v, "") }
/// `JSON.stringify(v, null, space)`: indented, one entry per line (`{\n  "a": 1\n}`; `{}` and `[]` when empty).
/// `space` as JS takes it: a number of spaces (`2`, at most 10) or a string (`"\t"`, its first 10 characters).
pub fn stringify_with(v: &Value, space: impl Into<Space>) -> R<Option<String>> { imp::stringify(v, &space.into().gap()) }

/// `JSON.stringify`'s `space`: a number of spaces or a string
#[derive(Clone, Debug, PartialEq)]
pub enum Space { Spaces(usize), Text(String) }
impl Space {
    /// the indent of one level (JS: at most 10 spaces, or the string's first 10 characters)
    fn gap(&self) -> String {
        match self {
            Space::Spaces(n) => " ".repeat((*n).min(10)),
            // (JS counts UTF-16 units; the same for every character outside the astral planes)
            Space::Text(t) => t.chars().take(10).collect(),
        }
    }
}
impl From<usize> for Space { fn from(n: usize) -> Space { Space::Spaces(n) } }
impl From<u32> for Space { fn from(n: u32) -> Space { Space::Spaces(n as usize) } }
impl From<i32> for Space { fn from(n: i32) -> Space { Space::Spaces(n.max(0) as usize) } }
impl From<&str> for Space { fn from(t: &str) -> Space { Space::Text(t.to_string()) } }
impl From<String> for Space { fn from(t: String) -> Space { Space::Text(t) } }
/// `JSON.parse(text)`: a `SyntaxError` (as a `TypeError` natively) for bad JSON
pub fn parse(text: &str) -> R<Value> { imp::parse(text) }

#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use super::*;
    use crate::js::{thrown_from_js, value_from_js, value_to_js, Js};
    unsafe extern "C" {
        // (`{ u: 1 }` for undefined, else `{ s: text }`; JSON.stringify runs through crate::js::try1, one function per module)
        #[link_name = "js:const = (v, gap) => { const s = JSON.stringify(v, null, gap); return s === undefined ? { u: 1 } : { s }; }"]
        fn stringify_fn() -> Js;
        #[link_name = "js:= $0($1, $2)"]
        fn call_in(t: Js, f: Js, v: Js) -> Js;
        #[link_name = "js:= $0($1, $2, $3)"]
        fn call2_in(t: Js, f: Js, v: Js, gap: Js) -> Js;
        #[link_name = "js:= JSON.parse"]
        fn parse_fn() -> Js;
        #[link_name = "js:= $0[\"@port/throw\"]"] fn thrown(r: Js) -> Js;
        #[link_name = "js:= \"u\" in $0"] fn is_undef(r: Js) -> bool;
        #[link_name = "js:= $0.s"] fn text_of(r: Js) -> String;
    }
    pub fn stringify(v: &Value, gap: &str) -> R<Option<String>> {
        let r = unsafe { call2_in(crate::js::try2(), stringify_fn(), value_to_js(v), crate::js::text(gap)) };
        if unsafe { crate::js::threw(r) } { return Err(thrown_from_js(unsafe { thrown(r) })) }
        Ok(if unsafe { is_undef(r) } { None } else { Some(unsafe { text_of(r) }) })
    }
    pub fn parse(text: &str) -> R<Value> {
        let r = unsafe { call_in(crate::js::try1(), parse_fn(), crate::js::text(text)) };
        if unsafe { crate::js::threw(r) } { return Err(thrown_from_js(unsafe { thrown(r) })) }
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
    /// `None`: left out (undefined, a function). `gap` is one level's indent (empty: no layout), `indent` this
    /// level's, as JS's SerializeJSONObject and SerializeJSONArray lay them out.
    fn write(v: &Value, o: &mut String, gap: &str, indent: &str) -> R<bool> {
        if v.is_undefined() || v.is_function() { return Ok(false) }
        if v.is_null() { o.push_str("null"); return Ok(true) }
        if v.is::<bool>() { o.push_str(if v.get::<bool>() { "true" } else { "false" }); return Ok(true) }
        if v.is::<String>() { quote(&v.get::<String>(), o); return Ok(true) }
        if v.is::<&'static str>() { quote(v.get::<&'static str>(), o); return Ok(true) }
        let n = v.to_number();
        if !n.is_nan() || v.is::<f64>() || v.is::<f32>() { o.push_str(&num(n)); return Ok(true) }
        let Some(obj) = Object::from_value(v) else { return Err(Thrown::new(TypeError("JSON.stringify: a value it cannot write".into()))) };
        let inner = format!("{indent}{gap}");
        let mut parts: Vec<String> = vec![];
        let (open, close) = if obj.is_array() {
            let len = obj.get(&PropertyKey::str("length"))?.to_number() as u32;
            for i in 0..len {
                let mut part = String::new();
                if !write(&obj.get(&PropertyKey::index(i))?, &mut part, gap, &inner)? { part = "null".into() }
                parts.push(part);
            }
            ('[', ']')
        } else {
            for k in obj.keys()? {
                let mut part = String::new();
                if write(&obj.get(&k)?, &mut part, gap, &inner)? {
                    let mut entry = String::new();
                    quote(&k.as_str().unwrap_or_default(), &mut entry);
                    entry.push_str(if gap.is_empty() { ":" } else { ": " });
                    entry.push_str(&part);
                    parts.push(entry);
                }
            }
            ('{', '}')
        };
        o.push(open);
        if !parts.is_empty() {
            if gap.is_empty() { o.push_str(&parts.join(",")) }
            else { o.push('\n'); o.push_str(&inner); o.push_str(&parts.join(&format!(",\n{inner}"))); o.push('\n'); o.push_str(indent) }
        }
        o.push(close);
        Ok(true)
    }
    pub fn stringify(v: &Value, gap: &str) -> R<Option<String>> { let mut o = String::new(); Ok(if write(v, &mut o, gap, "")? { Some(o) } else { None }) }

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
