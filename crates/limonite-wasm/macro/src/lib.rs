//! `#[wasm]` (see the limonite-wasm crate). One expansion serves three builds, told apart by `cfg`:
//!
//! * natively (neither `limonite` nor `limonite_wasm`): `async fn f(..) -> T { body(..) }`, ready on its first poll;
//! * the wasm build (`limonite_wasm`, LLVM to wasm32-unknown-unknown): the same, plus an `extern "C"` export of `body`
//!   taking pointers and lengths for slices and strings;
//! * the JS build (`limonite` without `limonite_wasm`): a stub that waits for the module, then has the glue
//!   (crates/limonite-wasm/js/limonite-wasm.js) copy the arguments in, call the export and copy the result out.
use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as T2};
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{parse_macro_input, FnArg, GenericArgument, ItemFn, Pat, PathArguments, ReturnType, Type};

#[proc_macro_attribute]
pub fn wasm(attr: TokenStream, item: TokenStream) -> TokenStream {
    let attr = T2::from(attr);
    let f = parse_macro_input!(item as ItemFn);
    match expand(attr, f) { Ok(t) => t.into(), Err(e) => e.to_compile_error().into() }
}

/// What crosses: numbers by value, slices and strings copied through the module's memory
#[derive(Clone, Copy)]
enum Num { I8, I16, I32, U8, U16, U32, Usize, Isize, I64, U64, F32, F64, Bool }
impl Num {
    fn from(t: &Type) -> Option<Num> {
        let Type::Path(p) = t else { return None };
        if p.qself.is_some() || p.path.segments.len() != 1 { return None }
        Some(match p.path.segments[0].ident.to_string().as_str() {
            "i8" => Num::I8, "i16" => Num::I16, "i32" => Num::I32, "u8" => Num::U8, "u16" => Num::U16, "u32" => Num::U32,
            "usize" => Num::Usize, "isize" => Num::Isize, "i64" => Num::I64, "u64" => Num::U64, "f32" => Num::F32,
            "f64" => Num::F64, "bool" => Num::Bool, _ => return None,
        })
    }
    /// the name the glue reads (usize and isize are 32 bits on both web sides)
    fn js(self) -> &'static str {
        match self {
            Num::I8 => "i8", Num::I16 => "i16", Num::I32 | Num::Isize => "i32", Num::U8 => "u8", Num::U16 => "u16",
            Num::U32 | Num::Usize => "u32", Num::I64 => "i64", Num::U64 => "u64", Num::F32 => "f32", Num::F64 => "f64", Num::Bool => "bool",
        }
    }
    /// an element of a slice or Vec that crosses: a typed array's element type on the JS side
    fn elem(self) -> bool { !matches!(self, Num::Bool | Num::I64 | Num::U64) }
}
enum Param { Num(Num), Slice(Num), SliceMut(Num), Vec(Num), Str, String }
enum Ret { Unit, Num(Num), Vec(Num), String }

const SUPPORTED: &str = "What crosses: integers (i8..i64, u8..u64, usize, isize), f32, f64, bool, &str, String, and &[T], &mut [T] and Vec<T> of integers up to 32 bits, f32 or f64";

fn last_ident(t: &Type) -> Option<(String, &PathArguments)> {
    let Type::Path(p) = t else { return None };
    if p.qself.is_some() { return None }
    let s = p.path.segments.last()?;
    Some((s.ident.to_string(), &s.arguments))
}
fn one_arg(a: &PathArguments) -> Option<&Type> {
    let PathArguments::AngleBracketed(a) = a else { return None };
    if a.args.len() != 1 { return None }
    match &a.args[0] { GenericArgument::Type(t) => Some(t), _ => None }
}
fn unsupported(t: &Type, why: &str) -> syn::Error {
    let shown = quote!(#t).to_string().replace(" < ", "<").replace(" >", ">").replace("& ", "&");
    syn::Error::new(t.span(), format!("#[wasm]: `{shown}` cannot cross between JS and WebAssembly{why}. {SUPPORTED}. (serde types and handles are not built yet)"))
}
fn elem_of(t: &Type, whole: &Type) -> syn::Result<Num> {
    match Num::from(t) {
        Some(n) if n.elem() => Ok(n),
        Some(_) => Err(unsupported(whole, ": slices and vectors of bool, i64 or u64 are not built yet")),
        None => Err(unsupported(whole, "")),
    }
}
fn param(t: &Type) -> syn::Result<Param> {
    if let Some(n) = Num::from(t) { return Ok(Param::Num(n)) }
    match t {
        Type::Reference(r) => match &*r.elem {
            Type::Slice(s) => { let e = elem_of(&s.elem, t)?; Ok(if r.mutability.is_some() { Param::SliceMut(e) } else { Param::Slice(e) }) }
            e if r.mutability.is_none() && last_ident(e).is_some_and(|(n, a)| n == "str" && a.is_none()) => Ok(Param::Str),
            _ => Err(unsupported(t, "")),
        },
        _ => match last_ident(t) {
            Some((n, a)) if n == "String" && a.is_none() => Ok(Param::String),
            Some((n, a)) if n == "Vec" => match one_arg(a) { Some(e) => Ok(Param::Vec(elem_of(e, t)?)), None => Err(unsupported(t, "")) },
            _ => Err(unsupported(t, "")),
        },
    }
}
fn ret(r: &ReturnType) -> syn::Result<Ret> {
    let ReturnType::Type(_, t) = r else { return Ok(Ret::Unit) };
    if let Type::Tuple(tu) = &**t { if tu.elems.is_empty() { return Ok(Ret::Unit) } }
    if let Some(n) = Num::from(t) { return Ok(Ret::Num(n)) }
    match last_ident(t) {
        Some((n, a)) if n == "String" && a.is_none() => Ok(Ret::String),
        Some((n, a)) if n == "Vec" => match one_arg(a) { Some(e) => Ok(Ret::Vec(elem_of(e, t)?)), None => Err(unsupported(t, "")) },
        _ if matches!(**t, Type::Reference(_)) => Err(unsupported(t, ": a result is copied out, so it cannot borrow from the module's memory; return an owned String or Vec")),
        _ => Err(unsupported(t, "")),
    }
}

fn expand(attr: T2, f: ItemFn) -> syn::Result<T2> {
    if !attr.is_empty() {
        let s = attr.to_string();
        let msg = if s == "eager" {
            "#[wasm(eager)] is not built in this spike: the module loads on the first call, so the function is async. (Eager would instantiate it with a top-level await when the JS module loads and keep calls synchronous: see crates/limonite-wasm/src/lib.rs)"
        } else { "#[wasm] takes no options" };
        return Err(syn::Error::new(attr.span(), msg));
    }
    let sig = &f.sig;
    let err = |s: Span, m: &str| Err(syn::Error::new(s, format!("#[wasm]: {m}")));
    if let Some(a) = &sig.asyncness { return err(a.span(), "write the function synchronously: the macro makes it async (the module loads on the first call, so callers `.await` it on every target)") }
    if let Some(c) = &sig.constness { return err(c.span(), "a const fn cannot run in WebAssembly from JS") }
    if let Some(u) = &sig.unsafety { return err(u.span(), "an unsafe fn is not supported (its preconditions cannot be checked across the boundary)") }
    if let Some(a) = &sig.abi { return err(a.span(), "the function keeps the Rust ABI; the macro writes the wasm export") }
    if let Some(v) = &sig.variadic { return err(v.span(), "variadic functions cannot cross") }
    if let Some(p) = sig.generics.params.iter().find(|p| !matches!(p, syn::GenericParam::Lifetime(_))) {
        return err(p.span(), "a generic function cannot be exported: the wasm module has one monomorphic function per #[wasm] function")
    }
    if let Some(w) = &sig.generics.where_clause { return err(w.span(), "a where clause means generics, which cannot cross") }
    // where the function lives: its crate's library is what limonite builds to wasm (named after the crate)
    if std::env::var("CARGO_BIN_NAME").is_ok() {
        return err(sig.ident.span(), "a #[wasm] function goes in the crate's library (src/lib.rs and its modules): limonite builds the library to `<crate>.wasm`, not a binary")
    }
    let krate = std::env::var("CARGO_CRATE_NAME").unwrap_or_else(|_| "crate".into());

    let mut params = vec![];
    let mut names = vec![];
    for a in &sig.inputs {
        match a {
            FnArg::Receiver(r) => return err(r.span(), "goes on a free function, not a method: there is no `self` on the wasm side (a method can call a #[wasm] function)"),
            FnArg::Typed(pt) => {
                let Pat::Ident(pi) = &*pt.pat else { return err(pt.pat.span(), "parameters must be plain names (destructure inside the body)") };
                if pi.by_ref.is_some() || pi.subpat.is_some() { return err(pt.pat.span(), "parameters must be plain names") }
                params.push(param(&pt.ty)?);
                names.push(pi.ident.clone());
            }
        }
    }
    let result = ret(&sig.output)?;

    let attrs = &f.attrs;
    let vis = &f.vis;
    let name = &sig.ident;
    let gens = &sig.generics;
    let inputs = &sig.inputs;
    let output = &sig.output;
    let block = &f.block;
    let tys: Vec<&Type> = sig.inputs.iter().map(|a| match a { FnArg::Typed(t) => &*t.ty, _ => unreachable!() }).collect();
    let outer_inputs: Vec<T2> = names.iter().zip(&tys).map(|(n, t)| quote!(#n: #t)).collect();

    // ---- the wasm export: pointers and lengths in, a pointer to (ptr, len, cap) out for a Vec or String
    let mut wparams = vec![];
    let mut wlets = vec![];
    for (i, (p, n)) in params.iter().zip(&names).enumerate() {
        let (ptr, len) = (format_ident!("__p{i}"), format_ident!("__n{i}"));
        let ty = |n: Num| -> T2 { match n {
            Num::I8 => quote!(i8), Num::I16 => quote!(i16), Num::I32 => quote!(i32), Num::U8 => quote!(u8), Num::U16 => quote!(u16),
            Num::U32 => quote!(u32), Num::Usize => quote!(usize), Num::Isize => quote!(isize), Num::I64 => quote!(i64), Num::U64 => quote!(u64),
            Num::F32 => quote!(f32), Num::F64 => quote!(f64), Num::Bool => quote!(bool),
        } };
        match p {
            Param::Num(k) => { let t = ty(*k); wparams.push(quote!(#n: #t)) }
            Param::Slice(k) => { let t = ty(*k); wparams.push(quote!(#ptr: *const #t, #len: usize)); wlets.push(quote!(let #n = unsafe { ::core::slice::from_raw_parts(#ptr, #len) };)) }
            Param::SliceMut(k) => { let t = ty(*k); wparams.push(quote!(#ptr: *mut #t, #len: usize)); wlets.push(quote!(let #n = unsafe { ::core::slice::from_raw_parts_mut(#ptr, #len) };)) }
            Param::Vec(k) => { let t = ty(*k); wparams.push(quote!(#ptr: *mut #t, #len: usize)); wlets.push(quote!(let #n = unsafe { ::limonite_wasm::__rt::vec_from(#ptr, #len) };)) }
            Param::Str => { wparams.push(quote!(#ptr: *const u8, #len: usize)); wlets.push(quote!(let #n = unsafe { ::core::str::from_utf8_unchecked(::core::slice::from_raw_parts(#ptr, #len)) };)) }
            Param::String => { wparams.push(quote!(#ptr: *mut u8, #len: usize)); wlets.push(quote!(let #n = unsafe { ::limonite_wasm::__rt::string_from(#ptr, #len) };)) }
        }
    }
    let (wret, wconv) = match &result {
        Ret::Unit => (quote!(), quote!(r)),
        Ret::Num(_) => (quote!(#output), quote!(r)),
        Ret::Vec(_) => (quote!(-> *const usize), quote!(::limonite_wasm::__rt::ret_vec(r))),
        Ret::String => (quote!(-> *const usize), quote!(::limonite_wasm::__rt::ret_vec(::std::string::String::into_bytes(r)))),
    };
    let export = format!("limonite_wasm_{name}");

    // ---- the JS stub: a module-level constant naming the function (with the module's URL written out, so a bundler
    // sees `new URL("x.wasm", import.meta.url)` as an asset), then one call into the glue with the arguments as they are
    let ps: Vec<String> = params.iter().map(|p| match p {
        Param::Num(n) => n.js().to_string(), Param::Slice(n) => format!("&[{}]", n.js()), Param::SliceMut(n) => format!("&mut [{}]", n.js()),
        Param::Vec(n) => format!("Vec<{}>", n.js()), Param::Str => "&str".into(), Param::String => "String".into(),
    }).collect();
    let rs = match &result { Ret::Unit => String::new(), Ret::Num(n) => n.js().to_string(), Ret::Vec(n) => format!("Vec<{}>", n.js()), Ret::String => "String".into() };
    let bind = format!("js:const = {{./limonite-wasm.js#wasmFunction}}(new URL({:?}, import.meta.url), {:?}, {:?}, {:?})", format!("{krate}.wasm"), export, ps.join(","), rs);
    let call = format!("js:= $0({})", (1..=names.len()).map(|i| format!("${i}")).collect::<Vec<_>>().join(", "));
    let stub_out = match &result { Ret::Unit => quote!(), _ => quote!(#output) };

    let body_fn = quote_spanned! {name.span()=> __limonite_wasm_body };
    Ok(quote! {
        #[cfg(not(all(limonite, not(limonite_wasm))))]
        #(#attrs)*
        #vis async fn #name #gens (#(#outer_inputs),*) #output {
            #[inline(always)]
            fn #body_fn #gens (#inputs) #output #block
            #[cfg(limonite_wasm)]
            #[export_name = #export]
            extern "C" fn __limonite_wasm_export(#(#wparams),*) #wret {
                #(#wlets)*
                let r = #body_fn(#(#names),*);
                #wconv
            }
            #body_fn(#(#names),*)
        }

        #[cfg(all(limonite, not(limonite_wasm)))]
        #(#attrs)*
        #vis async fn #name #gens (#(#outer_inputs),*) #output {
            #[allow(improper_ctypes, clashing_extern_declarations)]
            unsafe extern "C" {
                #[link_name = #bind]
                fn __limonite_wasm_fn() -> ::limonite_wasm::__rt::Js;
                #[link_name = #call]
                fn __limonite_wasm_call(f: ::limonite_wasm::__rt::Js, #(#names: #tys),*) #stub_out;
            }
            let f = unsafe { __limonite_wasm_fn() };
            ::limonite_wasm::__rt::ready(f).await;
            unsafe { __limonite_wasm_call(f, #(#names),*) }
        }
    })
}
