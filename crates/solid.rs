//! Solid 2 for Rust. Thin: every function here is one call into `solid-js` or `@solidjs/web`.
pub extern crate js;
pub use js::{JsValue, closure0, closure1, undefined, unwrap, wrap};
pub use solid_macro::view;
use std::marker::PhantomData;

mod ffi {
    use js::JsValue;
    unsafe extern "C" {
        #[link_name = "js:solid-js#createSignal"]
        pub safe fn create_signal(v: JsValue) -> JsValue;
        #[link_name = "js:= {solid-js#createSignal}($0, { equals: false })"]
        pub safe fn create_signal_always(v: JsValue) -> JsValue;
        #[link_name = "js:get.0"]
        pub safe fn first(v: JsValue) -> JsValue;
        #[link_name = "js:= $0[0]"]
        pub safe fn at0(v: JsValue) -> JsValue;
        #[link_name = "js:= $0[1]"]
        pub safe fn at1(v: JsValue) -> JsValue;
        #[link_name = "js:= $0()"]
        pub safe fn call(f: JsValue) -> JsValue;
        #[link_name = "js:= $0($1)"]
        pub safe fn call_with(f: JsValue, v: JsValue);
        #[link_name = "js:solid-js#untrack"]
        pub safe fn untrack(f: JsValue) -> JsValue;
        #[link_name = "js:@solidjs/web#memo"]
        pub safe fn memo(f: JsValue) -> JsValue;
        #[link_name = "js:@solidjs/web#effect"]
        pub safe fn effect(get: JsValue, apply: JsValue);
        #[link_name = "js:@solidjs/web#insert"]
        pub safe fn insert(parent: JsValue, v: JsValue);
        #[link_name = "js:@solidjs/web#insert"]
        pub safe fn insert_before(parent: JsValue, v: JsValue, marker: JsValue);
        #[link_name = "js:= {@solidjs/web#insert}($0, $1, null)"]
        pub safe fn insert_last(parent: JsValue, v: JsValue);
        #[link_name = "js:= {@solidjs/web#createComponent}($0, {})"]
        pub safe fn component(f: JsValue) -> JsValue;
        #[link_name = "js:= {@solidjs/web#createComponent}({solid-js#For}, { get each() { return $0(); }, children: $1 })"]
        pub safe fn for_each(each: JsValue, f: JsValue) -> JsValue;
        #[link_name = "js:= {@solidjs/web#render}($0, document.body)"]
        pub safe fn render(f: JsValue);
        #[link_name = "js:get.firstChild"]
        pub safe fn first_child(n: JsValue) -> JsValue;
        #[link_name = "js:get.nextSibling"]
        pub safe fn next_sibling(n: JsValue) -> JsValue;
        #[link_name = "js:get.currentTarget"]
        pub safe fn current_target(e: JsValue) -> JsValue;
        #[link_name = "js:get.value"]
        pub safe fn value(e: JsValue) -> String;
        #[link_name = "js:= $0()"]
        pub safe fn instantiate(t: JsValue) -> JsValue;
    }
}
pub mod dom { pub use crate::ffi::{effect, first_child, insert, insert_before, insert_last, instantiate, next_sibling}; }

/// A DOM node.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Node(pub JsValue);
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Event(pub JsValue);
impl Event {
    /// The text of the input that the event happened on.
    #[inline]
    pub fn value(self) -> String { ffi::value(ffi::current_target(self.0)) }
}

/// A Solid signal. Copy, so closures can share it without cloning.
pub struct Signal<T> { pub get: JsValue, pub set: JsValue, t: PhantomData<T> }
impl<T> Clone for Signal<T> { #[inline] fn clone(&self) -> Self { *self } }
impl<T> Copy for Signal<T> {}
#[inline]
pub fn signal<T: 'static>(v: T) -> Signal<T> {
    let s = if const { std::mem::needs_drop::<T>() } { ffi::create_signal_always(wrap(v)) } else { ffi::create_signal(wrap(v)) };
    Signal { get: ffi::at0(s), set: ffi::at1(s), t: PhantomData }
}
impl<T: Clone + 'static> Signal<T> {
    #[inline]
    pub fn get(self) -> T { unwrap::<T>(ffi::call(self.get)) }
    #[inline]
    pub fn set(self, v: T) { ffi::call_with(self.set, wrap(v)) }
    #[inline]
    /// Solid passes the newest value to the function, even if earlier writes are not visible through `get` yet.
    pub fn update(self, mut f: impl FnMut(&mut T)) { ffi::call_with(self.set, js::closure1_now(move |mut v: T| { f(&mut v); v })) }
}

/// Things that can appear between tags. `M` only tells the implementations apart.
pub trait Child<M> { fn into_js(self) -> JsValue; }
pub struct Plain; pub struct Dynamic<M>(PhantomData<M>);
macro_rules! numbers { ($($t:ty)*) => { $(
    impl Child<Plain> for $t { #[inline] fn into_js(self) -> JsValue { wrap(self) } }
    impl Child<Plain> for Signal<$t> { #[inline] fn into_js(self) -> JsValue { self.get } }
)* } }
numbers!(i32 u32 usize u8 i8 u16 i16 f64);
impl Child<Plain> for &'static str { #[inline] fn into_js(self) -> JsValue { js::text(self) } }
impl Child<Plain> for String { #[inline] fn into_js(self) -> JsValue { js::text(&self) } }
impl Child<Plain> for Signal<String> { #[inline] fn into_js(self) -> JsValue { closure0(move || js::text(&self.get())) } }
impl Child<Plain> for Node { #[inline] fn into_js(self) -> JsValue { self.0 } }
impl Child<Plain> for JsValue { #[inline] fn into_js(self) -> JsValue { self } }
impl<M, T: Child<M>> Child<Dynamic<M>> for Option<T> { #[inline] fn into_js(self) -> JsValue { match self { Some(x) => x.into_js(), None => undefined() } } }
impl<M, R: Child<M> + 'static, F: Fn() -> R + 'static> Child<Dynamic<Dynamic<M>>> for F { #[inline] fn into_js(self) -> JsValue { closure0(move || self().into_js()) } }

/// Shows `then()` while `when()` is true.
#[inline]
pub fn show(when: impl Fn() -> bool + 'static, then: impl Fn() -> Node + 'static) -> JsValue {
    let m = ffi::memo(closure0(when));
    closure0(move || if unwrap::<bool>(ffi::call(m)) { then().0 } else { undefined() })
}
/// One row per item.
#[inline]
pub fn each<T: 'static, I: IntoIterator<Item = T>>(items: impl Fn() -> I + 'static, row: impl Fn(T) -> Node + 'static) -> JsValue {
    ffi::for_each(closure0(move || js::array(items().into_iter().collect::<Vec<T>>())), closure1(move |x: T| row(x).0))
}
#[inline]
pub fn component(f: impl Fn() -> Node + 'static) -> Node { Node(ffi::component(closure0(move || f().0))) }
#[inline]
pub fn mount(f: impl Fn() -> Node + 'static) { ffi::render(closure0(move || component_once(&f))) }
#[inline]
fn component_once(f: &impl Fn() -> Node) -> JsValue { f().0 }
