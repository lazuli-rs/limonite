//! Code splitting: `split!(f as fn(..) -> ..)`, a [`Promise`] of the function `f`. On the web (limonite), `f` and what only
//! it reaches go into a module of their own, loaded when the program first gets here: the module that loads first is
//! smaller by that much. Natively the promise is already resolved with `f`.
//!
//! ```ignore
//! let page = port::split!(settings_page as fn() -> View).await?;
//! page()
//! ```
//!
//! `f` must be a function's name (a path), so the backend sees what to split off; `as` gives the fn pointer type the
//! promise holds. Where limonite cannot split (`f` is reached from the first module anyway), the promise resolves with `f`
//! all the same, and the build says so.
use crate::Promise;

/// (natively) `f`, already there
pub fn ready<P: Clone + 'static>(f: P) -> Promise<P> { Promise::resolve(f) }

/// (the web) the promise `js:split` gives, of the function itself
#[cfg(limonite)]
pub fn from_js<P: Clone + 'static>(p: crate::web::Js, decode: fn(crate::web::Js) -> P) -> Promise<P> { Promise::from_js_decoded(p, decode) }

/// `split!(f as fn(A) -> R)`: a `Promise<fn(A) -> R>` of `f`, loaded on the web from a module of its own (see the
/// module's documentation)
#[macro_export]
macro_rules! split {
    ($f:path as $t:ty) => {{
        #[allow(unexpected_cfgs)]
        #[cfg(limonite)]
        let p = {
            // (declared here, where `f` is named: the backend splits at this call. One link name may be declared with
            // several function types; it is only ever JS)
            #[allow(clashing_extern_declarations, improper_ctypes)]
            unsafe extern "C" {
                #[link_name = "js:split"] fn __limonite_split(f: $t) -> $crate::web::Js;
                #[link_name = "js:= $0 /* split */"] fn __limonite_split_fn(v: $crate::web::Js) -> $t;
            }
            $crate::split::from_js::<$t>(unsafe { __limonite_split($f) }, |v| unsafe { __limonite_split_fn(v) })
        };
        #[allow(unexpected_cfgs)]
        #[cfg(not(limonite))]
        let p = $crate::split::ready::<$t>($f);
        p
    }};
}

/// (the web) The split point's function whose `type_name` is `key`, loading: a JS Promise of it, as its split point
/// would load it (`None`: the program has no split point for that function). Before hydrating a server's page, the
/// chunks the server rendered from.
#[cfg(limonite)]
pub fn preload(key: &str) -> Option<crate::web::Js> {
    #[allow(improper_ctypes)]
    unsafe extern "C" {
        #[link_name = "js:= (typeof $splits !== \"undefined\" && $splits[$0] ? $splits[$0]() : undefined)"]
        fn by_key(key: &str) -> crate::web::Js;
    }
    let p = unsafe { by_key(key) };
    (!crate::web::value_from_js(p).is_undefined()).then_some(p)
}
