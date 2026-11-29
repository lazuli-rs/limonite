//! What JS code may throw: any value. Here, any Rust value (with `Debug`), shared, compared by identity as JS
//! compares a thrown object, and downcast to its type where JS would use `instanceof`. On the web, a value thrown
//! by JS code itself arrives wrapped (`JsThrown`, see js.rs) and keeps its identity when thrown on.
use core::any::Any;
use core::fmt;

pub trait ThrownValue: Any + fmt::Debug {
    fn as_any(&self) -> &dyn Any;
}
impl<T: Any + fmt::Debug> ThrownValue for T {
    fn as_any(&self) -> &dyn Any { self }
}

/// A thrown value: an error, or anything else JS code may `throw`. Cloning shares it; `same` is JS's `===`.
///
/// Natively a value thrown with [`Thrown::traced`] is visible to the cycle collector (an error holding the node that
/// threw it, as `NotReadyError.source` does, is a cycle once the node keeps the error); one thrown with `new` is not.
#[derive(Clone)]
pub struct Thrown(imp::Inner);

impl Thrown {
    pub fn new<E: Any + fmt::Debug>(e: E) -> Thrown { Thrown(imp::plain(e)) }
    /// A thrown value the collector sees into (natively; on the web the same as `new`): for an error holding objects
    /// that may hold it back.
    pub fn traced<E: Any + fmt::Debug + crate::obj::Trace>(e: E) -> Thrown { Thrown(imp::traced(e)) }
    /// `e instanceof E`
    pub fn is<E: Any>(&self) -> bool { imp::get(&self.0).as_any().is::<E>() }
    pub fn downcast_ref<E: Any>(&self) -> Option<&E> { imp::get(&self.0).as_any().downcast_ref::<E>() }
    /// the same thrown value (JS's `===` on what was thrown)
    pub fn same(&self, other: &Thrown) -> bool { self.addr() == other.addr() }
    /// what JS would show as its message: for a value thrown by JS code, `e.message` if it is an Error, else
    /// `String(e)`; `None` for a Rust value. Best effort: a value that cannot be formatted (a throwing `message`
    /// getter, an object with no `toString`) has the empty message, as `new Error(undefined)` does.
    pub fn js_message(&self) -> Option<String> {
        #[cfg(limonite)]
        if let Some(j) = self.downcast_ref::<crate::js::JsThrown>() {
            #[allow(improper_ctypes)]
            unsafe extern "C" { #[link_name = "js:= (() => { try { return String($0 instanceof Error ? $0.message : $0); } catch { return \"\"; } })()"] fn msg(v: crate::js::Js) -> String; }
            return Some(unsafe { msg(j.0) })
        }
        None
    }
    /// The name of the JS error class it is (`"TypeError"`, `"SyntaxError"`, `"URIError"`, ...) on both sides: a
    /// built-in's error natively, a JS `Error` (its `name`) on the web; `None` for anything else
    pub fn error_name(&self) -> Option<String> {
        if self.is::<TypeError>() { return Some("TypeError".into()) }
        if self.is::<RangeError>() { return Some("RangeError".into()) }
        if self.is::<SyntaxError>() { return Some("SyntaxError".into()) }
        if self.is::<URIError>() { return Some("URIError".into()) }
        #[cfg(limonite)]
        if let Some(j) = self.downcast_ref::<crate::js::JsThrown>() {
            #[allow(improper_ctypes)]
            unsafe extern "C" {
                #[link_name = "js:= $0 instanceof Error"] fn is_error(v: crate::js::Js) -> bool;
                #[link_name = "js:= (() => { try { return String($0.name); } catch { return \"Error\"; } })()"] fn name(v: crate::js::Js) -> String;
            }
            if unsafe { is_error(j.0) } { return Some(unsafe { name(j.0) }) }
        }
        None
    }
    /// identity as a number, for keys
    pub fn addr(&self) -> usize { imp::addr(&self.0) }
}
impl fmt::Debug for Thrown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(imp::get(&self.0), f) }
}

#[cfg(limonite)]
mod imp {
    use super::ThrownValue;
    use std::rc::Rc;
    pub type Inner = Rc<dyn ThrownValue>;
    pub fn plain<E: ThrownValue>(e: E) -> Inner { Rc::new(e) }
    pub fn traced<E: ThrownValue>(e: E) -> Inner { Rc::new(e) }
    pub fn get(i: &Inner) -> &dyn ThrownValue { &**i }
    pub fn addr(i: &Inner) -> usize { Rc::as_ptr(i) as *const () as usize }
}
#[cfg(not(limonite))]
mod imp {
    use super::ThrownValue;
    use crate::gc::Gc as Cc;
    use gcmodule::{Trace, Tracer};
    use std::rc::Rc;
    /// a value the collector sees into
    pub trait TracedValue: ThrownValue + Trace { fn value(&self) -> &dyn ThrownValue; }
    impl<T: ThrownValue + Trace> TracedValue for T { fn value(&self) -> &dyn ThrownValue { self } }
    pub struct Node(Box<dyn TracedValue>);
    impl Trace for Node {
        fn trace(&self, t: &mut Tracer) { self.0.trace(t) }
        fn is_type_tracked() -> bool { true }
    }
    #[derive(Clone)]
    pub enum Inner { Plain(Rc<dyn ThrownValue>), Traced(Cc<Node>) }
    pub fn plain<E: ThrownValue>(e: E) -> Inner { Inner::Plain(Rc::new(e)) }
    pub fn traced<E: ThrownValue + Trace>(e: E) -> Inner {
        if E::is_type_tracked() { Inner::Traced(Cc::new(Node(Box::new(e)))) } else { Inner::Plain(Rc::new(e)) }
    }
    pub fn get(i: &Inner) -> &dyn ThrownValue { match i { Inner::Plain(r) => &**r, Inner::Traced(c) => c.0.value() } }
    pub fn addr(i: &Inner) -> usize { match i { Inner::Plain(r) => Rc::as_ptr(r) as *const () as usize, Inner::Traced(c) => &**c as *const Node as usize } }
    /// one edge to the node each holder owns a count of (as `Value` does): never traced through a shared `Rc`
    pub fn trace(i: &Inner, t: &mut Tracer) { if let Inner::Traced(c) = i { c.trace(t) } }
}

/// JS's `TypeError`, for the errors the built-ins themselves throw (a promise resolved with itself)
#[derive(Clone, PartialEq, Eq)]
pub struct TypeError(pub String);
/// JS's `RangeError` (natively: an invalid array length)
#[derive(Clone, PartialEq, Eq)]
pub struct RangeError(pub String);
/// JS's `SyntaxError` (natively: an invalid regular expression)
#[derive(Clone, PartialEq, Eq)]
pub struct SyntaxError(pub String);
/// JS's `URIError` (natively: `decodeURIComponent` of a malformed escape)
#[derive(Clone, PartialEq, Eq)]
pub struct URIError(pub String);
// As JS shows an error (`TypeError: message`), written plainly: a derived `Debug` would escape the message as a Rust
// string literal, which costs the web build Rust's escaping tables (`limonite size --why`)
impl fmt::Debug for TypeError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("TypeError: ")?; f.write_str(&self.0) } }
impl fmt::Debug for RangeError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("RangeError: ")?; f.write_str(&self.0) } }
impl fmt::Debug for SyntaxError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("SyntaxError: ")?; f.write_str(&self.0) } }
impl fmt::Debug for URIError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("URIError: ")?; f.write_str(&self.0) } }
#[cfg(not(limonite))]
impl crate::obj::Trace for Thrown {
    fn trace(&self, t: &mut gcmodule::Tracer) { imp::trace(&self.0, t) }
    fn is_type_tracked() -> bool { true }
}
