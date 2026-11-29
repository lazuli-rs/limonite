//! `port` (working name): JS's built-ins as Rust types, for code written once and compiled two ways.
//!
//! Compiled to JS by limonite (`cfg(limonite)`), each type *is* the JS built-in: a [`Promise`] is a JS `Promise`, and
//! [`queue_microtask`] is `queueMicrotask`. Compiled natively, each has a Rust implementation that keeps the JS contract,
//! down to the order of microtasks: [`Promise`] follows the ECMAScript algorithm on a small event loop
//! ([`run`] drives it). Code written against these types (code hoisted from a JS project, such as Lazuli from Solid)
//! means the same on both targets. Every `cfg` stays inside this crate.
//!
//! What is here so far: JS objects ([`Obj`], [`Slot`], [`Value`]), [`Array`], [`Set`], [`queue_microtask`], timers,
//! [`Promise`], [`Thrown`] (what JS code may throw), Rust `async` on top of promises ([`spawn_local`],
//! [`test_async`]), [`URL`] and [`URLSearchParams`], [`RegExp`], [`FormData`], [`set_interval`] and [`Date::now`]. See
//! PORT.md for the plan.
#![allow(clippy::new_without_default)]
// On the web, a `js:` import is a JS template, typed by each declaration of it: the same template declared in two
// modules with different Rust types (`$0.get($1)` for a Map and for a FormData) is two correct imports, which rustc's
// lint for one C symbol declared twice would otherwise warn about in every build that uses port.
#![cfg_attr(limonite, allow(clashing_extern_declarations))]

// (first: port's own modules use its thread_local!)
#[macro_use]
mod tls;
pub use tls::{AccessError, LocalKey};
pub mod console;
mod collections;
mod event_loop;
mod date;
mod form_data;
#[cfg(not(limonite))]
mod gc;
mod obj;
mod num;
mod object;
mod promise;
mod task;
mod thrown;
#[cfg(limonite)]
mod js;
/// The web side's JS values, for bindings that meet JS callers (limonite only)
#[cfg(limonite)]
pub mod web { pub use crate::js::{mark_thrown, set_thrown_out, thrown_from_js, thrown_to_js, value_from_js, value_to_js, Js, JsAny, JsThrown}; }

pub use collections::{Array, Ephemerons, Key, KeyId, Map, Set, WeakKeyed, WeakMap, WeakSet};
pub use object::{Descriptor, Object, PropertyKey, Proxy, ProxyHandler, Symbol};
pub use obj::{collect, FnValue, Func, MaybeStr, Null, Obj, Slot, Trace, TracedSig, Undefined, Value};
pub mod json;
pub mod split;
/// `fetch`: JS's on the web, ureq natively (feature `fetch`)
pub mod fetch;
pub use fetch::{Headers, Prepared, Request, Response};
#[cfg(any(limonite, feature = "fetch"))]
pub use fetch::fetch;
pub use num::{number_to_string, sort_by_key, string_to_number};
pub use event_loop::{clear_interval, clear_timeout, queue_microtask, run, run_ready, set_interval, set_timeout, set_waker, Interval, Timeout};
pub use date::Date;
pub use form_data::FormData;
pub use promise::{Next, Out, Promise, Resolvers};
pub use task::{spawn_local, test_async, PromiseFuture};
pub use thrown::{RangeError, SyntaxError, Thrown, TypeError, URIError};
/// `URL`, `URLSearchParams`, `encodeURIComponent` and its kin: JS's on the web, the WHATWG URL Standard natively
pub mod url;
pub use url::{decode_uri, decode_uri_component, encode_uri, encode_uri_component, URLSearchParams, URL};
/// `RegExp`: JS's on the web, an ECMAScript regex engine natively
pub mod regexp;
pub use regexp::{RegExp, RegExpMatch};
