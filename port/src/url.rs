//! JS's `URL` and `URLSearchParams`, and `encodeURIComponent` and its kin.
//!
//! On the web each is JS's own. Natively, `URL` is the `url` crate, which implements the WHATWG URL Standard that
//! browsers follow (its `quirks` module is the Standard's getters and setters, used here for all of them), and
//! `URLSearchParams` its `application/x-www-form-urlencoded` parser and serializer.
//!
//! As in JS, both are handles: a clone is the same URL. A URL's `search_params()` is linked to it both ways: changing
//! the parameters changes the URL's query, and setting the URL's `search` (or `href`) changes the parameters.
//! Errors are JS's: `new URL` of something that isn't a URL is a `TypeError`, a malformed `%` escape in
//! `decodeURIComponent` a `URIError` (`Thrown::error_name` tells them apart on both sides).
#![allow(clippy::upper_case_acronyms)]

use crate::Thrown;
type R<T> = Result<T, Thrown>;

/// JS's `URL`
#[derive(Clone)]
pub struct URL(imp::Url);
/// JS's `URLSearchParams`
#[derive(Clone)]
pub struct URLSearchParams(imp::Params);

impl URL {
    /// `new URL(input, base)`: a `TypeError` when `input` (against `base`) isn't a URL
    pub fn new(input: &str, base: Option<&str>) -> R<URL> { imp::new(input, base).map(URL) }
    /// `URL.parse(input, base)`: `None` where `new URL` throws
    pub fn parse(input: &str, base: Option<&str>) -> Option<URL> { URL::new(input, base).ok() }
    /// `URL.canParse(input, base)`
    pub fn can_parse(input: &str, base: Option<&str>) -> bool { URL::new(input, base).is_ok() }
    pub fn href(&self) -> String { imp::get(&self.0, imp::Part::Href) }
    pub fn origin(&self) -> String { imp::get(&self.0, imp::Part::Origin) }
    pub fn protocol(&self) -> String { imp::get(&self.0, imp::Part::Protocol) }
    pub fn username(&self) -> String { imp::get(&self.0, imp::Part::Username) }
    pub fn password(&self) -> String { imp::get(&self.0, imp::Part::Password) }
    pub fn host(&self) -> String { imp::get(&self.0, imp::Part::Host) }
    pub fn hostname(&self) -> String { imp::get(&self.0, imp::Part::Hostname) }
    pub fn port(&self) -> String { imp::get(&self.0, imp::Part::Port) }
    pub fn pathname(&self) -> String { imp::get(&self.0, imp::Part::Pathname) }
    pub fn search(&self) -> String { imp::get(&self.0, imp::Part::Search) }
    pub fn hash(&self) -> String { imp::get(&self.0, imp::Part::Hash) }
    /// `url.href = ..`: a `TypeError` when the new value isn't a URL (the URL stays as it was)
    pub fn set_href(&self, v: &str) -> R<()> { imp::set_href(&self.0, v) }
    // The other setters never throw: a value the Standard can't use leaves the URL as it was, as in JS.
    pub fn set_protocol(&self, v: &str) { imp::set(&self.0, imp::Part::Protocol, v) }
    pub fn set_username(&self, v: &str) { imp::set(&self.0, imp::Part::Username, v) }
    pub fn set_password(&self, v: &str) { imp::set(&self.0, imp::Part::Password, v) }
    pub fn set_host(&self, v: &str) { imp::set(&self.0, imp::Part::Host, v) }
    pub fn set_hostname(&self, v: &str) { imp::set(&self.0, imp::Part::Hostname, v) }
    pub fn set_port(&self, v: &str) { imp::set(&self.0, imp::Part::Port, v) }
    pub fn set_pathname(&self, v: &str) { imp::set(&self.0, imp::Part::Pathname, v) }
    pub fn set_search(&self, v: &str) { imp::set(&self.0, imp::Part::Search, v) }
    pub fn set_hash(&self, v: &str) { imp::set(&self.0, imp::Part::Hash, v) }
    /// `url.searchParams`: the URL's query as parameters, linked to it both ways
    pub fn search_params(&self) -> URLSearchParams { URLSearchParams(imp::params_of(&self.0)) }
    /// `url.toJSON()` (the same as `href`)
    pub fn to_json(&self) -> String { self.href() }
}
impl core::fmt::Display for URL {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { f.write_str(&self.href()) }
}
impl core::fmt::Debug for URL {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { f.write_str("URL(")?; f.write_str(&self.href())?; f.write_str(")") }
}

impl URLSearchParams {
    /// `new URLSearchParams()`
    pub fn new() -> URLSearchParams { URLSearchParams::parse("") }
    /// `new URLSearchParams(init)` from a query string (a leading `?` is skipped)
    pub fn parse(init: &str) -> URLSearchParams { URLSearchParams(imp::params_parse(init)) }
    /// `new URLSearchParams([[name, value], ...])`
    pub fn from_pairs<K: AsRef<str>, V: AsRef<str>>(pairs: impl IntoIterator<Item = (K, V)>) -> URLSearchParams {
        let p = URLSearchParams::new();
        for (k, v) in pairs { p.append(k.as_ref(), v.as_ref()) }
        p
    }
    pub fn size(&self) -> usize { imp::size(&self.0) }
    pub fn append(&self, name: &str, value: &str) { imp::append(&self.0, name, value) }
    /// `delete(name)`, or with `Some(value)` only the pairs with that value too
    pub fn delete(&self, name: &str, value: Option<&str>) { imp::delete(&self.0, name, value) }
    pub fn get(&self, name: &str) -> Option<String> { imp::get_one(&self.0, name) }
    pub fn get_all(&self, name: &str) -> Vec<String> { imp::get_all(&self.0, name) }
    /// `has(name)`, or with `Some(value)` a pair with that value too
    pub fn has(&self, name: &str, value: Option<&str>) -> bool { imp::has(&self.0, name, value) }
    /// `set(name, value)`: the first pair named `name` gets the value, the others go; appended when there is none
    pub fn set(&self, name: &str, value: &str) { imp::set_one(&self.0, name, value) }
    /// `sort()`: by name, stable, comparing UTF-16 code units as JS does
    pub fn sort(&self) { imp::sort(&self.0) }
    /// the pairs, in order (`[...params]`)
    pub fn entries(&self) -> Vec<(String, String)> { imp::entries(&self.0) }
    pub fn keys(&self) -> Vec<String> { self.entries().into_iter().map(|e| e.0).collect() }
    pub fn values(&self) -> Vec<String> { self.entries().into_iter().map(|e| e.1).collect() }
    /// `forEach((value, key) => ..)`: by position over the live list, as JS's does (a pair appended in `f` is
    /// visited; deleting the current pair skips the next)
    pub fn for_each(&self, mut f: impl FnMut(String, String)) {
        let mut i = 0;
        while let Some((k, v)) = imp::entry_at(&self.0, i) { f(v, k); i += 1 }
    }
}
impl Default for URLSearchParams { fn default() -> Self { URLSearchParams::new() } }
/// `params.toString()`: `application/x-www-form-urlencoded`, without a `?`
impl core::fmt::Display for URLSearchParams {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { f.write_str(&imp::serialize(&self.0)) }
}
impl core::fmt::Debug for URLSearchParams {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { f.write_str("URLSearchParams(")?; f.write_str(&imp::serialize(&self.0))?; f.write_str(")") }
}

/// `encodeURIComponent(s)`: UTF-8 percent-encoded, except `A-Z a-z 0-9 - _ . ! ~ * ' ( )`
pub fn encode_uri_component(s: &str) -> String { imp::encode(s, false) }
/// `encodeURI(s)`: as `encode_uri_component`, also keeping `; / ? : @ & = + $ , #`
pub fn encode_uri(s: &str) -> String { imp::encode(s, true) }
/// `decodeURIComponent(s)`: a `URIError` for a malformed escape or one that isn't UTF-8
pub fn decode_uri_component(s: &str) -> R<String> { imp::decode(s, false) }
/// `decodeURI(s)`: as `decode_uri_component`, but escapes of `; / ? : @ & = + $ , #` stay as they are
pub fn decode_uri(s: &str) -> R<String> { imp::decode(s, true) }

// ---- natively: the url crate
#[cfg(not(limonite))]
mod imp {
    use super::R;
    use crate::thrown::{Thrown, TypeError, URIError};
    use std::cell::RefCell;
    use std::rc::Rc;
    use url::quirks;

    #[derive(Clone)]
    pub struct Url(Rc<RefCell<url::Url>>);
    /// a list of its own, or the query of a URL (read from it and written back to it, which is what keeps them linked)
    #[derive(Clone)]
    pub enum Params { Own(Rc<RefCell<Vec<(String, String)>>>), Of(Rc<RefCell<url::Url>>) }
    pub enum Part { Href, Origin, Protocol, Username, Password, Host, Hostname, Port, Pathname, Search, Hash }

    fn invalid() -> Thrown { Thrown::new(TypeError("Invalid URL".into())) }
    pub fn new(input: &str, base: Option<&str>) -> R<Url> {
        let base = match base { Some(b) => Some(url::Url::parse(b).map_err(|_| invalid())?), None => None };
        url::Url::options().base_url(base.as_ref()).parse(input).map(|u| Url(Rc::new(RefCell::new(u)))).map_err(|_| invalid())
    }
    pub fn get(u: &Url, p: Part) -> String {
        let u = u.0.borrow();
        match p {
            Part::Href => quirks::href(&u).to_string(), Part::Origin => quirks::origin(&u), Part::Protocol => quirks::protocol(&u).to_string(),
            Part::Username => quirks::username(&u).to_string(), Part::Password => quirks::password(&u).to_string(),
            Part::Host => quirks::host(&u).to_string(), Part::Hostname => quirks::hostname(&u).to_string(), Part::Port => quirks::port(&u).to_string(),
            Part::Pathname => quirks::pathname(&u).to_string(), Part::Search => quirks::search(&u).to_string(), Part::Hash => quirks::hash(&u).to_string(),
        }
    }
    pub fn set_href(u: &Url, v: &str) -> R<()> { quirks::set_href(&mut u.0.borrow_mut(), v).map_err(|_| invalid()) }
    pub fn set(u: &Url, p: Part, v: &str) {
        let mut u = u.0.borrow_mut();
        let _ = match p {
            Part::Protocol => quirks::set_protocol(&mut u, v), Part::Username => quirks::set_username(&mut u, v),
            Part::Password => quirks::set_password(&mut u, v), Part::Host => quirks::set_host(&mut u, v),
            Part::Hostname => quirks::set_hostname(&mut u, v), Part::Port => quirks::set_port(&mut u, v),
            Part::Pathname => { quirks::set_pathname(&mut u, v); Ok(()) } Part::Search => { quirks::set_search(&mut u, v); Ok(()) }
            Part::Hash => { quirks::set_hash(&mut u, v); Ok(()) }
            Part::Href | Part::Origin => Ok(()),
        };
    }
    pub fn params_of(u: &Url) -> Params { Params::Of(u.0.clone()) }
    pub fn params_parse(init: &str) -> Params { Params::Own(Rc::new(RefCell::new(parse(init.strip_prefix('?').unwrap_or(init))))) }
    fn parse(q: &str) -> Vec<(String, String)> { url::form_urlencoded::parse(q.as_bytes()).into_owned().collect() }
    fn list(p: &Params) -> Vec<(String, String)> {
        match p { Params::Own(l) => l.borrow().clone(), Params::Of(u) => parse(u.borrow().query().unwrap_or("")) }
    }
    fn ser(l: &[(String, String)]) -> String { url::form_urlencoded::Serializer::new(String::new()).extend_pairs(l).finish() }
    /// the Standard's "update steps": the URL's query becomes the list serialized, or none for an empty list
    fn change(p: &Params, f: impl FnOnce(&mut Vec<(String, String)>)) {
        match p {
            Params::Own(l) => f(&mut l.borrow_mut()),
            Params::Of(u) => {
                let mut l = parse(u.borrow().query().unwrap_or(""));
                f(&mut l);
                let s = ser(&l);
                u.borrow_mut().set_query(if s.is_empty() { None } else { Some(&s) });
            }
        }
    }
    pub fn size(p: &Params) -> usize { list(p).len() }
    pub fn append(p: &Params, k: &str, v: &str) { change(p, |l| l.push((k.into(), v.into()))) }
    pub fn delete(p: &Params, k: &str, v: Option<&str>) { change(p, |l| l.retain(|e| !(e.0 == k && v.is_none_or(|v| e.1 == v)))) }
    pub fn get_one(p: &Params, k: &str) -> Option<String> { list(p).into_iter().find(|e| e.0 == k).map(|e| e.1) }
    pub fn get_all(p: &Params, k: &str) -> Vec<String> { list(p).into_iter().filter(|e| e.0 == k).map(|e| e.1).collect() }
    pub fn has(p: &Params, k: &str, v: Option<&str>) -> bool { list(p).iter().any(|e| e.0 == k && v.is_none_or(|v| e.1 == v)) }
    pub fn set_one(p: &Params, k: &str, v: &str) {
        change(p, |l| match l.iter().position(|e| e.0 == k) {
            Some(i) => { l[i].1 = v.into(); let mut j = 0; l.retain(|e| { j += 1; j - 1 <= i || e.0 != k }) }
            None => l.push((k.into(), v.into())),
        })
    }
    pub fn sort(p: &Params) { change(p, |l| l.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()))) }
    pub fn entries(p: &Params) -> Vec<(String, String)> { list(p) }
    pub fn entry_at(p: &Params, i: usize) -> Option<(String, String)> { list(p).into_iter().nth(i) }
    pub fn serialize(p: &Params) -> String { ser(&list(p)) }

    pub fn encode(s: &str, uri: bool) -> String {
        let mut o = String::with_capacity(s.len());
        for c in s.chars() {
            if c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) || uri && ";/?:@&=+$,#".contains(c) { o.push(c); continue }
            let mut b = [0u8; 4];
            for x in c.encode_utf8(&mut b).bytes() { o.push('%'); o.push(hex(x >> 4)); o.push(hex(x & 15)) }
        }
        o
    }
    fn hex(n: u8) -> char { b"0123456789ABCDEF"[n as usize] as char }
    /// ECMAScript's Decode: each `%XX` (and the continuation escapes of a UTF-8 sequence) back to its character;
    /// `decodeURI` leaves escapes of its reserved characters as they are
    pub fn decode(s: &str, uri: bool) -> R<String> {
        let err = || Thrown::new(URIError("URI malformed".into()));
        let b = s.as_bytes();
        let byte = |i: usize| -> Option<u8> {
            if b.get(i) != Some(&b'%') { return None }
            let h = |c: u8| (c as char).to_digit(16);
            Some((h(*b.get(i + 1)?)? * 16 + h(*b.get(i + 2)?)?) as u8)
        };
        let mut o: Vec<u8> = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            if b[i] != b'%' { o.push(b[i]); i += 1; continue }
            let first = byte(i).ok_or_else(err)?;
            if first < 0x80 {
                if uri && b";/?:@&=+$,#".contains(&first) { o.extend_from_slice(&b[i..i + 3]) } else { o.push(first) }
                i += 3;
                continue;
            }
            let n = first.leading_ones() as usize;
            if !(2..=4).contains(&n) { return Err(err()) }
            let mut seq = vec![first];
            for k in 1..n {
                let c = byte(i + 3 * k).ok_or_else(err)?;
                if c & 0xC0 != 0x80 { return Err(err()) }
                seq.push(c);
            }
            // (overlong forms and surrogates aren't UTF-8: from_utf8 refuses them)
            let ch = std::str::from_utf8(&seq).map_err(|_| err())?;
            o.extend_from_slice(ch.as_bytes());
            i += 3 * n;
        }
        String::from_utf8(o).map_err(|_| err())
    }
}

// ---- on the web: JS's own
#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use super::R;
    use crate::js::{text, thrown_from_js, threw, try1, try2, Js};

    #[derive(Clone, Copy)]
    pub struct Url(Js);
    #[derive(Clone, Copy)]
    pub struct Params(Js);
    pub enum Part { Href, Origin, Protocol, Username, Password, Host, Hostname, Port, Pathname, Search, Hash }

    unsafe extern "C" {
        // (`globalThis.`: the module's own classes, this crate's `URL` among them, would shadow JS's)
        #[link_name = "js:const = (i, b) => new globalThis.URL(i, b)"] fn url_new() -> Js;
        #[link_name = "js:const = (u, v) => { u.href = v; }"] fn href_set() -> Js;
        #[link_name = "js:= $0($1, $2, $3)"] fn call2(t: Js, f: Js, a: Js, b: Js) -> Js;
        #[link_name = "js:= $0($1, $2)"] fn call1(t: Js, f: Js, a: Js) -> Js;
        #[link_name = "js:= $0[\"@port/throw\"]"] fn thrown(r: Js) -> Js;
        #[link_name = "js:= undefined"] fn undef() -> Js;
        #[link_name = "js:= String($0[$1])"] fn prop(o: Js, k: &str) -> String;
        #[link_name = "js:= ($0[$1] = $2, undefined)"] fn put(o: Js, k: &str, v: &str);
        #[link_name = "js:= $0.searchParams"] fn search_params(u: Js) -> Js;
        #[link_name = "js:= new globalThis.URLSearchParams($0)"] fn params_new(init: &str) -> Js;
        #[link_name = "js:= $0.size"] fn size_of(p: Js) -> usize;
        #[link_name = "js:= ($0.append($1, $2), undefined)"] fn p_append(p: Js, k: &str, v: &str);
        #[link_name = "js:= ($0.delete($1), undefined)"] fn p_delete(p: Js, k: &str);
        #[link_name = "js:= ($0.delete($1, $2), undefined)"] fn p_delete_value(p: Js, k: &str, v: &str);
        #[link_name = "js:= $0.has($1)"] fn p_has(p: Js, k: &str) -> bool;
        #[link_name = "js:= $0.has($1, $2)"] fn p_has_value(p: Js, k: &str, v: &str) -> bool;
        #[link_name = "js:= $0.get($1)"] fn p_get(p: Js, k: &str) -> Js;
        #[link_name = "js:= $0 === null"] fn is_null(v: Js) -> bool;
        #[link_name = "js:= $0"] fn string_of(v: Js) -> String;
        #[link_name = "js:= $0.getAll($1)"] fn p_get_all(p: Js, k: &str) -> Js;
        #[link_name = "js:= ($0.set($1, $2), undefined)"] fn p_set(p: Js, k: &str, v: &str);
        #[link_name = "js:= ($0.sort(), undefined)"] fn p_sort(p: Js);
        #[link_name = "js:= [...$0]"] fn p_entries(p: Js) -> Js;
        // (the pair at a position of the live list, as forEach reads it; undefined past the end)
        #[link_name = "js:= (() => { let j = 0; for (const e of $0) if (j++ === $1) return e; })()"] fn p_entry_at(p: Js, i: usize) -> Js;
        #[link_name = "js:= $0 === undefined"] fn is_undef(v: Js) -> bool;
        #[link_name = "js:= $0.toString()"] fn p_string(p: Js) -> String;
        #[link_name = "js:= $0.length"] fn len(a: Js) -> usize;
        #[link_name = "js:= $0[$1]"] fn at(a: Js, i: usize) -> Js;
        #[link_name = "js:= $0[$1][0]"] fn key_at(a: Js, i: usize) -> String;
        #[link_name = "js:= $0[$1][1]"] fn value_at(a: Js, i: usize) -> String;
        #[link_name = "js:= encodeURIComponent($0)"] fn enc_component(s: &str) -> String;
        #[link_name = "js:= encodeURI($0)"] fn enc_uri(s: &str) -> String;
        #[link_name = "js:= decodeURIComponent"] fn dec_component() -> Js;
        #[link_name = "js:= decodeURI"] fn dec_uri() -> Js;
    }
    fn res(r: Js) -> R<Js> { if unsafe { threw(r) } { Err(thrown_from_js(unsafe { thrown(r) })) } else { Ok(r) } }
    pub fn new(input: &str, base: Option<&str>) -> R<Url> {
        let b = match base { Some(b) => text(b), None => unsafe { undef() } };
        res(unsafe { call2(try2(), url_new(), text(input), b) }).map(Url)
    }
    fn name(p: Part) -> &'static str {
        match p { Part::Href => "href", Part::Origin => "origin", Part::Protocol => "protocol", Part::Username => "username", Part::Password => "password",
            Part::Host => "host", Part::Hostname => "hostname", Part::Port => "port", Part::Pathname => "pathname", Part::Search => "search", Part::Hash => "hash" }
    }
    pub fn get(u: &Url, p: Part) -> String { unsafe { prop(u.0, name(p)) } }
    pub fn set_href(u: &Url, v: &str) -> R<()> { res(unsafe { call2(try2(), href_set(), u.0, text(v)) }).map(|_| ()) }
    pub fn set(u: &Url, p: Part, v: &str) { if !matches!(p, Part::Href | Part::Origin) { unsafe { put(u.0, name(p), v) } } }
    pub fn params_of(u: &Url) -> Params { Params(unsafe { search_params(u.0) }) }
    pub fn params_parse(init: &str) -> Params { Params(unsafe { params_new(init) }) }
    pub fn size(p: &Params) -> usize { unsafe { size_of(p.0) } }
    pub fn append(p: &Params, k: &str, v: &str) { unsafe { p_append(p.0, k, v) } }
    pub fn delete(p: &Params, k: &str, v: Option<&str>) { match v { Some(v) => unsafe { p_delete_value(p.0, k, v) }, None => unsafe { p_delete(p.0, k) } } }
    pub fn get_one(p: &Params, k: &str) -> Option<String> { let v = unsafe { p_get(p.0, k) }; if unsafe { is_null(v) } { None } else { Some(unsafe { string_of(v) }) } }
    pub fn get_all(p: &Params, k: &str) -> Vec<String> { let a = unsafe { p_get_all(p.0, k) }; (0..unsafe { len(a) }).map(|i| unsafe { string_of(at(a, i)) }).collect() }
    pub fn has(p: &Params, k: &str, v: Option<&str>) -> bool { match v { Some(v) => unsafe { p_has_value(p.0, k, v) }, None => unsafe { p_has(p.0, k) } } }
    pub fn set_one(p: &Params, k: &str, v: &str) { unsafe { p_set(p.0, k, v) } }
    pub fn sort(p: &Params) { unsafe { p_sort(p.0) } }
    pub fn entries(p: &Params) -> Vec<(String, String)> { let a = unsafe { p_entries(p.0) }; (0..unsafe { len(a) }).map(|i| unsafe { (key_at(a, i), value_at(a, i)) }).collect() }
    pub fn entry_at(p: &Params, i: usize) -> Option<(String, String)> {
        let e = unsafe { p_entry_at(p.0, i) };
        if unsafe { is_undef(e) } { None } else { Some(unsafe { (string_of(at(e, 0)), string_of(at(e, 1))) }) }
    }
    pub fn serialize(p: &Params) -> String { unsafe { p_string(p.0) } }
    pub fn encode(s: &str, uri: bool) -> String { if uri { unsafe { enc_uri(s) } } else { unsafe { enc_component(s) } } }
    pub fn decode(s: &str, uri: bool) -> R<String> {
        let f = if uri { unsafe { dec_uri() } } else { unsafe { dec_component() } };
        res(unsafe { call1(try1(), f, text(s)) }).map(|v| unsafe { string_of(v) })
    }
}
