//! `fetch(request)`: an HTTP request (method, URL, headers, a text body) in; status, headers and the text body out,
//! as a [`Promise`].
//!
//! On the web it is JS's own `fetch`: a [`Request`] becomes a JS `Request` (`new Request(url, init)`, which checks and
//! normalizes it), and the response's body is read with `text()`. A relative URL is resolved by the host (in a page,
//! against the page's address; Node has no base and rejects it).
//!
//! Natively (feature `fetch`) it is ureq, a small blocking HTTP/1.1 client, run on a thread of its own for each
//! request; the outcome is handed back on this thread's event loop (checked by a timer while requests are in flight,
//! so [`crate::run`] waits for them, and a host stepping [`crate::run_ready`] wakes for them). `https` needs the
//! `fetch-tls` feature (rustls with the webpki roots); without it an `https` request rejects, saying so.
//!
//! One contract, JS's, on both: [`Request::prepare`] is `new Request(url, init)` (the method's case normalized for
//! the standard ones, `CONNECT`/`TRACE`/`TRACK` and a body on `GET`/`HEAD` refused, header names checked and
//! lowercased, values trimmed, a text body given `content-type: text/plain;charset=UTF-8` unless one is set, the URL
//! parsed and serialized); a [`Headers`] list is sorted by name with repeated names joined by `", "`, as JS's
//! `Headers` iterates. An HTTP error status is a response, not a rejection; a network failure rejects with a
//! `TypeError`. Not here yet: binary bodies, streaming, `AbortSignal`, credentials and CORS modes (the browser's
//! defaults apply on the web).
use crate::thrown::{Thrown, TypeError};

/// A header list as JS's `Headers` iterates it: lowercase names, sorted, a repeated name's values joined by `", "`
/// (`set-cookie` stays one entry per value)
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Headers(Vec<(String, String)>);
impl Headers {
    pub fn new() -> Headers { Headers(vec![]) }
    /// `headers.get(name)`
    pub fn get(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.0.iter().find(|(k, _)| *k == name).map(|(_, v)| v.as_str())
    }
    /// `[...headers]`
    pub fn entries(&self) -> &[(String, String)] { &self.0 }
    /// `headers.append(name, value)`: the `TypeError` JS throws for an invalid name or value
    pub fn append(&mut self, name: &str, value: &str) -> Result<(), Thrown> {
        if name.is_empty() || !name.bytes().all(is_token) {
            return Err(type_error(&["Headers.append: \"", name, "\" is an invalid header name."]))
        }
        let value = value.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
        if value.bytes().any(|b| matches!(b, 0 | b'\r' | b'\n')) {
            return Err(type_error(&["Headers.append: \"", value, "\" is an invalid header value."]))
        }
        self.push(name.to_ascii_lowercase(), value.to_string());
        Ok(())
    }
    /// (an entry known to be valid, from a response)
    fn push(&mut self, name: String, value: String) {
        if name != "set-cookie" {
            if let Some(e) = self.0.iter_mut().find(|(k, _)| *k == name) { e.1.push_str(", "); e.1.push_str(&value); return }
        }
        // sorted by name, a new value of `set-cookie` after the others (a stable insertion)
        let at = self.0.iter().position(|(k, _)| k.as_str() > name.as_str()).unwrap_or(self.0.len());
        self.0.insert(at, (name, value));
    }
    pub fn has(&self, name: &str) -> bool { self.get(name).is_some() }
}
impl core::fmt::Debug for Headers {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Headers(")?;
        for (i, (k, v)) in self.0.iter().enumerate() { if i > 0 { f.write_str(", ")? } f.write_str(k)?; f.write_str(": ")?; f.write_str(v)? }
        f.write_str(")")
    }
}

/// What to send: built like JS's `new Request(url, { method, headers, body })`
#[derive(Clone)]
pub struct Request { method: String, url: String, headers: Vec<(String, String)>, body: Option<String> }
impl Request {
    /// a `GET` of `url`
    pub fn new(url: &str) -> Request { Request { method: "GET".into(), url: url.into(), headers: vec![], body: None } }
    pub fn method(mut self, method: &str) -> Request { self.method = method.into(); self }
    /// appends a header (checked by `prepare`, as JS checks `init.headers`)
    pub fn header(mut self, name: &str, value: &str) -> Request { self.headers.push((name.into(), value.into())); self }
    /// a text body (sent as UTF-8)
    pub fn body(mut self, text: impl Into<String>) -> Request { self.body = Some(text.into()); self }
    /// `new Request(url, init)`: the request as it will be sent, or the `TypeError` JS throws for it
    pub fn prepare(&self) -> Result<Prepared, Thrown> { imp::prepare(self) }
}

/// A checked, normalized request (what `new Request` holds)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared { pub method: String, pub url: String, pub headers: Headers, pub body: Option<String> }

/// What came back: the status, the headers, the final URL (after redirects) and the body as text (invalid UTF-8
/// replaced, as JS's `text()` does)
#[derive(Clone, Debug)]
pub struct Response { pub status: u16, pub status_text: String, pub url: String, pub headers: Headers, pub body: String }
impl Response {
    /// `response.ok`: a 2xx status
    pub fn ok(&self) -> bool { (200..300).contains(&self.status) }
}

/// `fetch(request)`: resolves with the response once its body is read (any status); rejects with a `TypeError` when
/// the request is invalid or the network fails. Natively it needs the `fetch` feature: without it there is no client,
/// and code calling this does not compile (never a request that quietly fails).
#[cfg(any(limonite, feature = "fetch"))]
pub fn fetch(req: &Request) -> crate::Promise<Response> { imp::fetch(req) }

fn type_error(parts: &[&str]) -> Thrown { let mut s = String::new(); for p in parts { s.push_str(p) } Thrown::new(TypeError(s)) }
/// an HTTP token character (RFC 9110), what a method or a header name is made of
fn is_token(b: u8) -> bool { b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b) }

// ---- natively: JS's `new Request` checks, then ureq
#[cfg(not(limonite))]
mod imp {
    use super::{is_token, type_error, Headers, Prepared, Request};
    use crate::thrown::Thrown;

    pub fn prepare(r: &Request) -> Result<Prepared, Thrown> {
        let url = parse_url(&r.url)?;
        let m = &r.method;
        if m.is_empty() || !m.bytes().all(is_token) { return Err(type_error(&["'", m, "' is not a valid HTTP method."])) }
        let up = m.to_ascii_uppercase();
        if matches!(up.as_str(), "CONNECT" | "TRACE" | "TRACK") { return Err(type_error(&["'", &up, "' HTTP method is unsupported."])) }
        // the standard methods are normalized; any other keeps its case (JS's `patch` stays `patch`)
        let method = if matches!(up.as_str(), "DELETE" | "GET" | "HEAD" | "OPTIONS" | "POST" | "PUT") { up } else { m.clone() };
        if r.body.is_some() && (method == "GET" || method == "HEAD") { return Err(type_error(&["Request with GET/HEAD method cannot have body."])) }
        let mut headers = Headers::new();
        for (k, v) in &r.headers { headers.append(k, v)? }
        if r.body.is_some() && !headers.has("content-type") { headers.push("content-type".into(), "text/plain;charset=UTF-8".into()) }
        Ok(Prepared { method, url, headers, body: r.body.clone() })
    }

    /// The URL as JS's `URL` serializes it, for what a request needs: an absolute URL (there is no page to resolve a
    /// relative one against); for http(s) and ws(s), the scheme and host lowercased, a default port dropped, an empty
    /// path made `/`, dot segments resolved, and characters outside each part's set percent-encoded as UTF-8. Not
    /// here: non-ASCII host names (JS converts them to punycode; refused), IPv6 normalization, `\` as `/`.
    fn parse_url(s: &str) -> Result<String, Thrown> {
        let bad = || type_error(&["Failed to parse URL from ", s]);
        let s2 = s.trim_matches(|c: char| c <= ' ');
        let colon = s2.find(':').ok_or_else(bad)?;
        let scheme = &s2[..colon];
        if scheme.is_empty() || !scheme.as_bytes()[0].is_ascii_alphabetic() || !scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b)) { return Err(bad()) }
        let scheme = scheme.to_ascii_lowercase();
        let rest = &s2[colon + 1..];
        let default_port = match scheme.as_str() { "http" | "ws" => Some("80"), "https" | "wss" => Some("443"), "ftp" => Some("21"), _ => None };
        let Some(default_port) = default_port else { return Ok(format!("{scheme}:{rest}")) };
        let rest = rest.strip_prefix("//").ok_or_else(bad)?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(end);
        let (userinfo, hostport) = match authority.rfind('@') { Some(i) => (Some(&authority[..i]), &authority[i + 1..]), None => (None, authority) };
        let (host, port) = match hostport.rfind(':') { Some(i) if !hostport[i..].contains(']') => (&hostport[..i], Some(&hostport[i + 1..])), _ => (hostport, None) };
        if host.is_empty() || !host.is_ascii() || host.bytes().any(|b| b <= b' ' || b"<>^|%".contains(&b)) { return Err(bad()) }
        if let Some(p) = port { if !p.bytes().all(|b| b.is_ascii_digit()) || p.parse::<u32>().map_or(!p.is_empty(), |n| n > 65535) { return Err(bad()) } }
        let mut out = scheme.clone();
        out.push_str("://");
        if let Some(u) = userinfo { encode(&mut out, u, b" \"#<>?`{}/:;=@[\\]^|"); out.push('@') }
        out.push_str(&host.to_ascii_lowercase());
        // a port of 0-padded digits is its number; the default one is left out
        if let Some(p) = port.filter(|p| !p.is_empty()) { let n = p.parse::<u32>().unwrap().to_string(); if n != default_port { out.push(':'); out.push_str(&n) } }
        let (before_frag, frag) = match tail.find('#') { Some(i) => (&tail[..i], Some(&tail[i + 1..])), None => (tail, None) };
        let (path, query) = match before_frag.find('?') { Some(i) => (&before_frag[..i], Some(&before_frag[i + 1..])), None => (before_frag, None) };
        // dot segments, as the URL parser resolves them
        let mut segs: Vec<&str> = vec![];
        let parts: Vec<&str> = if path.is_empty() { vec![""] } else { path[1..].split('/').collect() };
        for (i, seg) in parts.iter().enumerate() {
            let last = i == parts.len() - 1;
            match *seg {
                "." | "%2e" | "%2E" => { if last { segs.push("") } }
                ".." | ".%2e" | ".%2E" | "%2e." | "%2E." | "%2e%2e" | "%2E%2E" | "%2e%2E" | "%2E%2e" => { segs.pop(); if last { segs.push("") } }
                s => segs.push(s),
            }
        }
        for seg in &segs { out.push('/'); encode(&mut out, seg, b" \"#<>?`{}") }
        if segs.is_empty() { out.push('/') }
        if let Some(q) = query { out.push('?'); encode(&mut out, q, b" \"#<>'") }
        if let Some(f) = frag { out.push('#'); encode(&mut out, f, b" \"<>`") }
        Ok(out)
    }
    /// percent-encodes the C0 controls, DEL, any non-ASCII character (as UTF-8) and the given ASCII characters
    fn encode(out: &mut String, s: &str, set: &[u8]) {
        for &b in s.as_bytes() {
            if b < 0x20 || b >= 0x7f || set.contains(&b) { const H: &[u8; 16] = b"0123456789ABCDEF"; out.push('%'); out.push(H[(b >> 4) as usize] as char); out.push(H[(b & 15) as usize] as char) }
            else { out.push(b as char) }
        }
    }

    #[cfg(feature = "fetch")]
    pub use net::fetch;
    #[cfg(feature = "fetch")]
    mod net {
        use super::super::{Headers, Prepared, Request, Response};
        use crate::{event_loop::set_timeout, promise::{Promise, Resolvers}, thrown::{Thrown, TypeError}};
        use std::cell::{Cell, RefCell};
        use std::sync::mpsc::{channel, Receiver, TryRecvError};

        type Outcome = Result<Response, String>;
        crate::thread_local! {
            /// requests in flight: each one's channel from its thread, and its promise's resolving functions
            static INFLIGHT: RefCell<Vec<(Receiver<Outcome>, Resolvers<Response>)>> = const { RefCell::new(Vec::new()) };
            /// the polling timer's delay (ms), while one is set; 0: none
            static DELAY: Cell<f64> = const { Cell::new(0.0) };
        }

        pub fn fetch(r: &Request) -> Promise<Response> {
            let p = match super::prepare(r) { Ok(p) => p, Err(e) => return Promise::reject(e) };
            let (promise, resolvers) = Promise::with_resolvers();
            let (tx, rx) = channel();
            let spawned = std::thread::Builder::new().name("port-fetch".into()).spawn(move || { let _ = tx.send(send(p)); });
            if let Err(e) = spawned { return Promise::reject(Thrown::new(TypeError(format!("fetch failed: no thread for the request ({e})")))) }
            INFLIGHT.with(|v| v.borrow_mut().push((rx, resolvers)));
            if DELAY.get() == 0.0 { DELAY.set(1.0); set_timeout(poll, 1.0); }
            promise
        }

        /// settles what has finished; checks again while anything is in flight, backing off from 1 ms to 16 ms while
        /// nothing arrives (each arrival starts again at 1 ms)
        fn poll() {
            let mut done = vec![];
            INFLIGHT.with(|v| {
                let mut v = v.borrow_mut();
                let mut i = 0;
                while i < v.len() {
                    match v[i].0.try_recv() {
                        Ok(o) => done.push((o, v.swap_remove(i).1)),
                        Err(TryRecvError::Disconnected) => done.push((Err("the request's thread stopped".into()), v.swap_remove(i).1)),
                        Err(TryRecvError::Empty) => i += 1,
                    }
                }
            });
            let any = !done.is_empty();
            for (o, r) in done {
                match o { Ok(resp) => r.resolve(resp), Err(m) => r.reject(Thrown::new(TypeError(format!("fetch failed: {m}")))) }
            }
            if INFLIGHT.with(|v| v.borrow().is_empty()) { DELAY.set(0.0); return }
            let d = if any { 1.0 } else { (DELAY.get() * 2.0).min(16.0) };
            DELAY.set(d);
            set_timeout(poll, d);
        }

        /// one agent for every request (its connection pool is shared by the request threads): redirects followed up
        /// to 20 times, as JS's fetch; an error status is a response
        fn agent() -> &'static ureq::Agent {
            static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
            AGENT.get_or_init(|| ureq::Agent::config_builder().http_status_as_error(false).max_redirects(20).allow_non_standard_methods(true).build().into())
        }

        /// (on the request's thread)
        fn send(p: Prepared) -> Outcome {
            #[cfg(not(feature = "fetch-tls"))]
            if p.url.starts_with("https:") { return Err("https needs port's `fetch-tls` feature natively".into()) }
            if !(p.url.starts_with("http:") || p.url.starts_with("https:")) { return Err(format!("unsupported scheme in {}", p.url)) }
            // the fragment stays on the client
            let url = p.url.split('#').next().unwrap_or_default();
            let mut b = ureq::http::Request::builder().method(p.method.as_str()).uri(url);
            for (k, v) in p.headers.entries() { b = b.header(k.as_str(), v.as_str()) }
            let res = match p.body {
                Some(body) => b.body(body).map_err(|e| e.to_string()).and_then(|r| agent().run(r).map_err(|e| e.to_string())),
                None => b.body(()).map_err(|e| e.to_string()).and_then(|r| agent().run(r).map_err(|e| e.to_string())),
            };
            let mut res = res?;
            use ureq::ResponseExt;
            let final_url = res.get_uri().to_string();
            let status = res.status();
            let mut headers = Headers::new();
            for (k, v) in res.headers() { headers.push(k.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()) }
            let bytes = res.body_mut().with_config().limit(u64::MAX).read_to_vec().map_err(|e| e.to_string())?;
            Ok(Response { status: status.as_u16(), status_text: status.canonical_reason().unwrap_or("").into(), url: final_url, headers, body: String::from_utf8_lossy(&bytes).into_owned() })
        }
    }
}

// ---- on the web: JS's `Request` and `fetch`
#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use super::{Headers, Prepared, Request, Response};
    use crate::js::{text, thrown_from_js, Js};
    use crate::{promise::Promise, thrown::Thrown};
    unsafe extern "C" {
        #[link_name = "js:= []"]
        fn arr() -> Js;
        #[link_name = "js:= ($0.push([$1, $2]), undefined)"]
        fn push_pair(a: Js, k: Js, v: Js);
        #[link_name = "js:= undefined"]
        fn undef() -> Js;
        // (`globalThis.`: the module's own functions and classes, this crate's `Request` and `fetch` among them, would
        // shadow JS's globals)
        // [request] or [undefined, what `new Request` threw]
        #[link_name = "js:= (() => { try { return [new globalThis.Request($0, { method: $1, headers: $2, body: $3 })]; } catch (e) { return [undefined, e]; } })()"]
        fn new_request(url: Js, method: Js, headers: Js, body: Js) -> Js;
        #[link_name = "js:= $0[0] !== undefined"]
        fn made(r: Js) -> bool;
        #[link_name = "js:= $0[0]"]
        fn first(r: Js) -> Js;
        #[link_name = "js:= $0[1]"]
        fn second(r: Js) -> Js;
        #[link_name = "js:= $0.method"]
        fn method(r: Js) -> String;
        #[link_name = "js:= $0.url"]
        fn url(r: Js) -> String;
        #[link_name = "js:= [...$0.headers]"]
        fn headers_of(r: Js) -> Js;
        #[link_name = "js:= $0.length"]
        fn len(a: Js) -> usize;
        #[link_name = "js:= $0[$1][0]"]
        fn key_at(a: Js, i: usize) -> String;
        #[link_name = "js:= $0[$1][1]"]
        fn value_at(a: Js, i: usize) -> String;
        #[link_name = "js:= globalThis.fetch($0).then(async (r) => ({ status: r.status, statusText: r.statusText, url: r.url, headers: [...r.headers], body: await r.text() }))"]
        fn fetch_(r: Js) -> Js;
        #[link_name = "js:= $0.status"]
        fn status(r: Js) -> f64;
        #[link_name = "js:= $0.statusText"]
        fn status_text(r: Js) -> String;
        #[link_name = "js:= $0.headers"]
        fn headers_list(r: Js) -> Js;
        #[link_name = "js:= $0.body"]
        fn body(r: Js) -> String;
    }
    fn headers_from(list: Js) -> Headers {
        let mut h = Headers::new();
        let n = unsafe { len(list) };
        // already in JS's order
        for i in 0..n { h.0.push(unsafe { (key_at(list, i), value_at(list, i)) }) }
        h
    }
    /// the JS `Request`, or what JS threw making it
    fn to_js(r: &Request) -> Result<Js, Thrown> {
        unsafe {
            let hs = arr();
            for (k, v) in &r.headers { push_pair(hs, text(k), text(v)) }
            let body = match &r.body { Some(b) => text(b), None => undef() };
            let out = new_request(text(&r.url), text(&r.method), hs, body);
            if made(out) { Ok(first(out)) } else { Err(thrown_from_js(second(out))) }
        }
    }
    pub fn prepare(r: &Request) -> Result<Prepared, Thrown> {
        let js = to_js(r)?;
        Ok(unsafe { Prepared { method: method(js), url: url(js), headers: headers_from(headers_of(js)), body: r.body.clone() } })
    }
    fn decode(r: Js) -> Response {
        unsafe { Response { status: status(r) as u16, status_text: status_text(r), url: url(r), headers: headers_from(headers_list(r)), body: body(r) } }
    }
    pub fn fetch(r: &Request) -> Promise<Response> {
        match to_js(r) { Ok(js) => Promise::from_js_decoded(unsafe { fetch_(js) }, decode), Err(e) => Promise::reject(e) }
    }
}
