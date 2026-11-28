//! JavaScript values for Rust programs compiled to JS.
#![allow(unused_variables, invalid_value)]
use std::marker::PhantomData;
use std::ptr::NonNull;

/// Any JavaScript value except `null` and `undefined`. Copying it copies the reference, as in JS.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct JsValue(NonNull<()>);

#[unsafe(link_section = "js:wrap")]
pub fn wrap<T>(x: T) -> JsValue { unreachable!() }
#[unsafe(link_section = "js:unwrap")]
pub fn unwrap<T>(x: JsValue) -> T { unreachable!() }
#[unsafe(link_section = "js:undefined")]
pub fn undefined() -> JsValue { unreachable!() }
/// A JS string with the same text.
#[unsafe(link_section = "js:text")]
pub fn text(s: &str) -> JsValue { unreachable!() }
#[unsafe(link_section = "js:array")]
pub fn array<T>(v: Vec<T>) -> JsValue { unreachable!() }
/// A Rust closure as a JS function. It is garbage collected like any other function.
#[unsafe(link_section = "js:closure0")]
pub fn closure0<R, F: FnMut() -> R + 'static>(f: F) -> JsValue { unreachable!() }
#[unsafe(link_section = "js:closure1")]
pub fn closure1<A, R, F: FnMut(A) -> R + 'static>(f: F) -> JsValue { unreachable!() }

/// Like `closure1`, for a function that JS calls before this call returns, so it may borrow.
#[unsafe(link_section = "js:closure1")]
pub fn closure1_now<A, R, F: FnMut(A) -> R>(f: F) -> JsValue { unreachable!() }

unsafe extern "C" {
    #[link_name = "js:#console.log"]
    pub safe fn log(s: &str);
}
pub struct Typed<T>(pub JsValue, pub PhantomData<T>);

// ---- JS-style async (ASYNC.md, stage 1)

/// `#[js::async_fn] async fn f(..) -> T { .. }` compiles to a JS `async function` returning `Promise<T>`.
/// Inside it, `.await` works on `Promise`s. Arguments must be owned or `'static`: the function keeps running after the
/// caller gets its Promise back.
pub use js_macro::async_fn;

/// A JS Promise that resolves to a `T`. Awaiting one that rejects stops the async function and rejects its own Promise
/// with the same reason, the way a panic does; use `.settled()` to handle rejection.
#[repr(transparent)]
pub struct Promise<T>(JsValue, PhantomData<T>);
impl<T> Clone for Promise<T> { fn clone(&self) -> Self { *self } }
impl<T> Copy for Promise<T> {}
impl<T> Promise<T> {
    /// A Promise from JS that resolves to a `T`. Nothing checks that it does.
    pub fn from_js(p: JsValue) -> Self { Promise(p, PhantomData) }
    pub fn js(self) -> JsValue { self.0 }
    /// A Promise that always resolves: to `Ok` with the value, or `Err` with the rejection reason.
    pub fn settled(self) -> Promise<Settled<T>> { Promise(settle(self.0), PhantomData) }
}
/// The outcome of a Promise, from `Promise::settled`.
#[repr(transparent)]
pub struct Settled<T>(JsValue, PhantomData<T>);
impl<T> Settled<T> {
    pub fn into_result(self) -> Result<T, JsValue> { if settled_ok(self.0) { Ok(unwrap(settled_value(self.0))) } else { Err(settled_value(self.0)) } }
}
#[unsafe(link_section = "js:settle")]
fn settle(p: JsValue) -> JsValue { unreachable!() }
unsafe extern "C" {
    #[link_name = "js:get.ok"]
    safe fn settled_ok(s: JsValue) -> bool;
    #[link_name = "js:get.v"]
    safe fn settled_value(s: JsValue) -> JsValue;
}

/// What `.await` becomes inside `#[js::async_fn]`.
#[diagnostic::on_unimplemented(message = "`.await` inside `#[js::async_fn]` works only on `js::Promise`, not on `{Self}`", note = "Rust futures are not supported yet (ASYNC.md, stage 2)")]
pub trait JsAwait { type Output; fn __js_await(self) -> Self::Output; }
impl<T> JsAwait for Promise<T> {
    type Output = T;
    #[unsafe(link_section = "js:await")]
    fn __js_await(self) -> T { unreachable!() }
}
#[doc(hidden)]
#[unsafe(link_section = "js:promise")]
pub fn __promise<T>(x: T) -> Promise<T> { unreachable!() }
#[doc(hidden)]
#[diagnostic::on_unimplemented(message = "arguments of a `#[js::async_fn]` must be owned or `'static`")]
pub fn __static_arg<T: 'static>(_: &T) {}
