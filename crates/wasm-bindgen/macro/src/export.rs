//! `#[wasm_bindgen]` on Rust items: exports to JS (the backend's side is compiler/src/exports.rs).
//!
//! The item stays as written. Next to it goes one Rust function per exported thing, taking and returning
//! `JsValue`s: it converts and checks each argument (`wasm_bindgen::__rt`), calls the item, and converts the result,
//! an `Err` becoming a thrown exception. Its `#[export_name]` is the descriptor the backend reads:
//! `js/1:export;<kind>;<class>;<name>;<params>;<TypeScript params>;<TypeScript result>`.
use super::{lit, Opts};
use proc_macro2::{Group, Span, TokenStream, TokenTree};
use quote::{format_ident, quote};
use syn::{FnArg, Pat, ReturnType, Type};

const FN_OPTS: &[&str] = &["js_name", "start", "constant", "skip_typescript", "constructor", "getter", "setter", "skip", "final", "structural", "unchecked_return_type", "unchecked_param_type", "return_description", "param_description"];
const STRUCT_OPTS: &[&str] = &["js_name", "inspectable", "getter_with_clone", "skip_typescript", "skip_jsdoc"];
const FIELD_OPTS: &[&str] = &["readonly", "skip", "js_name", "getter_with_clone", "skip_typescript", "getter", "setter"];

fn err<T>(s: Span, m: &str) -> syn::Result<T> { Err(syn::Error::new(s, format!("limonite: {m}"))) }
fn check(o: &Opts, known: &[&str], what: &str) -> syn::Result<()> {
    for (n, _, s) in &o.0 { if !known.contains(&n.as_str()) { return err(*s, &format!("`#[wasm_bindgen({n})]` on {what} is not supported yet")) } }
    Ok(())
}

/// A name usable as a JS parameter
fn js_param(n: &str) -> String {
    const RESERVED: &[&str] = &["break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "enum", "export", "extends", "false", "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return", "super", "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with", "yield", "let", "static", "await", "arguments", "eval", "implements", "interface", "package", "private", "protected", "public"];
    let n = n.trim_start_matches("r#");
    if RESERVED.contains(&n) || n.starts_with('$') { format!("{n}_") } else { n.to_string() }
}

/// `Self` in a type, written out (the wrappers are outside the impl block)
fn unself(t: TokenStream, me: &Type) -> TokenStream {
    t.into_iter().map(|tt| match tt {
        TokenTree::Ident(i) if i == "Self" => quote!(#me),
        TokenTree::Group(g) => { let mut n = Group::new(g.delimiter(), unself(g.stream(), me)); n.set_span(g.span()); TokenStream::from(TokenTree::Group(n)) }
        t => TokenStream::from(t),
    }).collect()
}

fn last(t: &Type) -> Option<(String, Vec<Type>)> {
    let Type::Path(p) = t else { return None };
    let s = p.path.segments.last()?;
    let args = match &s.arguments { syn::PathArguments::AngleBracketed(a) => a.args.iter().filter_map(|g| if let syn::GenericArgument::Type(t) = g { Some(t.clone()) } else { None }).collect(), _ => vec![] };
    Some((s.ident.to_string(), args))
}

/// The TypeScript type for a Rust type, as far as its spelling tells: `@Name` for a named type the backend resolves
/// (an exported class, a TypeScript global such as Function, else `any`)
fn ts(t: &Type, class: &str) -> String {
    match t {
        Type::Reference(r) => ts(&r.elem, class),
        Type::Tuple(t) if t.elems.is_empty() => "void".into(),
        Type::Slice(s) => match last(&s.elem).map(|x| x.0) { Some(n) => typed_array(&n).map(String::from).unwrap_or("any[]".into()), None => "any[]".into() },
        Type::Paren(p) => ts(&p.elem, class),
        Type::Group(g) => ts(&g.elem, class),
        _ => match last(t) {
            Some((n, a)) => match n.as_str() {
                "f32" | "f64" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "isize" | "usize" => "number".into(),
                "i64" | "u64" | "i128" | "u128" => "bigint".into(),
                "bool" => "boolean".into(),
                "char" | "String" | "str" => "string".into(),
                "JsValue" => "any".into(),
                "Self" => format!("@{class}"),
                "Option" => a.first().map(|x| format!("{} | undefined", ts(x, class))).unwrap_or("any".into()),
                "Result" => a.first().map(|x| ts(x, class)).unwrap_or("any".into()),
                "Vec" | "Box" => match a.first().and_then(last).map(|x| x.0) { Some(i) if typed_array(&i).is_some() => typed_array(&i).unwrap().into(), Some(i) if i == "JsValue" => "any[]".into(), _ => "any".into() },
                n => format!("@{n}"),
            },
            None => "any".into(),
        },
    }
}
fn typed_array(n: &str) -> Option<&'static str> {
    Some(match n { "u8" => "Uint8Array", "i8" => "Int8Array", "u16" => "Uint16Array", "i16" => "Int16Array", "u32" => "Uint32Array", "i32" => "Int32Array", "f32" => "Float32Array", "f64" => "Float64Array", _ => return None })
}

fn descriptor(kind: &str, class: &str, name: &str, params: &[String], ts_params: &[String], ts_ret: &str) -> syn::LitStr {
    lit(&format!("js/1:export;{kind};{class};{name};{};{};{ts_ret}", params.join(","), ts_params.join(",")))
}

/// One exported function's wrapper. `recv`: how `this` is taken (`&`, `&mut`, by value), for methods.
struct Wrapper<'a> {
    kind: &'a str,
    class: &'a str,
    js: String,
    rust: syn::Ident,
    at: String,
    recv: Option<Recv>,
    args: Vec<(syn::Ident, Type)>,
    ret: Option<Type>,
    is_async: bool,
    call: TokenStream,
    me: Option<&'a Type>,
}
#[derive(Clone, Copy, PartialEq)]
enum Recv { Ref, Mut, Value }

fn conv(n: &syn::Ident, t: &Type, at: &str, label: &str) -> (TokenStream, TokenStream) {
    let rt = quote!(::wasm_bindgen::__rt);
    match t {
        Type::Reference(r) if r.mutability.is_some() => { let e = &r.elem; (quote!(let mut #n = #rt::arg_mut::<#e>(&#n, #at, #label)?;), quote!(&mut *#n)) }
        Type::Reference(r) => { let e = &r.elem; (quote!(let #n = #rt::arg_ref::<#e>(&#n, #at, #label)?;), quote!(&*#n)) }
        t => (quote!(let #n = #rt::arg::<#t>(#n, #at, #label)?;), quote!(#n)),
    }
}

impl Wrapper<'_> {
    fn emit(&self) -> syn::Result<TokenStream> {
        let rt = quote!(::wasm_bindgen::__rt);
        let fix = |t: TokenStream| match self.me { Some(me) => unself(t, me), None => t };
        let mut params: Vec<TokenStream> = vec![];
        let mut convs: Vec<TokenStream> = vec![];
        let mut pass: Vec<TokenStream> = vec![];
        let at = &self.at;
        if let Some(r) = self.recv {
            let me = self.me.unwrap();
            params.push(quote!(this: ::wasm_bindgen::JsValue));
            let (c, p) = match r {
                Recv::Ref => (quote!(let this = #rt::arg_ref::<#me>(&this, #at, "this")?;), quote!(&*this)),
                Recv::Mut => (quote!(let mut this = #rt::arg_mut::<#me>(&this, #at, "this")?;), quote!(&mut *this)),
                Recv::Value => (quote!(let this = #rt::arg::<#me>(this, #at, "this")?;), quote!(this)),
            };
            convs.push(c);
            pass.push(p);
        }
        // the values first, then the borrows: a wrong argument is reported before anything is borrowed
        let mut order: Vec<usize> = (0..self.args.len()).collect();
        order.sort_by_key(|&i| matches!(self.args[i].1, Type::Reference(_)));
        let mut cv = vec![TokenStream::new(); self.args.len()];
        for (i, (n, t)) in self.args.iter().enumerate() {
            if self.is_async && matches!(t, Type::Reference(_)) { return err(n.span(), "an async export cannot take references: the Promise outlives the call") }
            params.push(quote!(#n: ::wasm_bindgen::JsValue));
            let label = js_param(&n.to_string());
            let t: Type = syn::parse2(fix(quote!(#t)))?;
            let (c, p) = conv(n, &t, at, &label);
            cv[i] = c;
            pass.push(p);
        }
        for i in order { convs.push(cv[i].clone()) }
        let call = &self.call;
        let call = quote!(#call(#(#pass),*));
        let body = if self.is_async {
            if self.recv.is_some_and(|r| r != Recv::Value) { return err(self.rust.span(), "an async export cannot borrow self: the Promise outlives the call") }
            quote! {
                #(#convs)*
                ::core::result::Result::Ok(::core::convert::Into::<::wasm_bindgen::JsValue>::into(::wasm_bindgen_futures::future_to_promise(async move { #rt::ReturnJs::ret(#call.await) })))
            }
        } else {
            quote! { #(#convs)* #rt::ReturnJs::ret(#call) }
        };
        let names: Vec<String> = self.args.iter().map(|a| js_param(&a.0.to_string())).collect();
        let tsp: Vec<String> = self.args.iter().map(|a| ts(&a.1, self.class)).collect();
        let mut tr = self.ret.as_ref().map(|t| ts(t, self.class)).unwrap_or("void".into());
        if self.is_async { tr = format!("Promise<{tr}>") }
        let d = descriptor(self.kind, self.class, &self.js, &names, &tsp, &tr);
        let rust = &self.rust;
        Ok(quote! {
            #[doc(hidden)]
            #[allow(non_snake_case, unused_mut, unused_variables, clippy::all)]
            #[unsafe(export_name = #d)]
            pub fn #rust(#(#params),*) -> ::wasm_bindgen::JsValue {
                #rt::finish((move || -> ::core::result::Result<::wasm_bindgen::JsValue, ::wasm_bindgen::JsValue> { #body })())
            }
        })
    }
}

fn arguments(sig: &syn::Signature) -> syn::Result<(Option<Recv>, Vec<(syn::Ident, Type)>)> {
    let mut recv = None;
    let mut args = vec![];
    for (i, a) in sig.inputs.iter().enumerate() {
        match a {
            FnArg::Receiver(r) => {
                if r.colon_token.is_some() { return err(r.self_token.span, "only `self`, `&self` and `&mut self` are supported for exported methods") }
                recv = Some(match (&r.reference, r.mutability) { (Some(_), Some(_)) => Recv::Mut, (Some(_), None) => Recv::Ref, (None, _) => Recv::Value });
            }
            FnArg::Typed(p) => {
                let n = match &*p.pat { Pat::Ident(x) => x.ident.clone(), _ => format_ident!("arg{i}") };
                if matches!(&*p.ty, Type::ImplTrait(_)) { return err(n.span(), "an exported function cannot take `impl Trait` (it must not be generic)") }
                args.push((n, (*p.ty).clone()));
            }
        }
    }
    Ok((recv, args))
}
fn not_generic(g: &syn::Generics, what: &str) -> syn::Result<()> {
    if g.params.iter().any(|p| !matches!(p, syn::GenericParam::Lifetime(_))) { return err(Span::call_site(), &format!("an exported {what} cannot be generic: JS calls one compiled version")) }
    Ok(())
}
fn ret(sig: &syn::Signature) -> Option<Type> { match &sig.output { ReturnType::Default => None, ReturnType::Type(_, t) => Some((**t).clone()) } }

/// `#[wasm_bindgen] fn f(..)`: `export function f(..)`; with `start`, called when the module loads
pub fn function(o: Opts, f: syn::ItemFn) -> syn::Result<TokenStream> {
    check(&o, FN_OPTS, "a function")?;
    not_generic(&f.sig.generics, "function")?;
    let (recv, args) = arguments(&f.sig)?;
    if recv.is_some() { return err(f.sig.ident.span(), "a free function with self") }
    let ident = &f.sig.ident;
    let js = o.get("js_name").unwrap_or(ident.to_string());
    let start = o.has("start");
    if start && !args.is_empty() { return err(ident.span(), "a start function takes no arguments") }
    // `constant` (limonite): called once when the module loads; JS imports its result under the name (a class
    // defined in JS, say: `export const NotReadyError = ..`)
    let constant = o.has("constant");
    if constant && !args.is_empty() { return err(ident.span(), "a constant export takes no arguments") }
    let w = Wrapper { kind: if start { "start" } else if constant { "const" } else { "fn" }, class: "", js: js.clone(), rust: format_ident!("__limonite_export_{}", ident), at: js, recv: None, args, ret: ret(&f.sig), is_async: f.sig.asyncness.is_some(), call: quote!(#ident), me: None };
    let wrapper = w.emit()?;
    Ok(quote! { #f #wrapper })
}

/// `#[wasm_bindgen] struct S`: `export class S`, whose objects hold the Rust value; `pub` fields as properties
pub fn structure(o: Opts, mut s: syn::ItemStruct) -> syn::Result<TokenStream> {
    check(&o, STRUCT_OPTS, "a struct")?;
    not_generic(&s.generics, "struct")?;
    if !s.generics.params.is_empty() { return err(s.ident.span(), "an exported struct cannot have lifetime parameters") }
    let ident = s.ident.clone();
    let class = o.get("js_name").unwrap_or(ident.to_string());
    let cl = lit(&class);
    let me: Type = syn::parse_quote!(#ident);
    let mut out = TokenStream::new();
    let rt = quote!(::wasm_bindgen::__rt);
    // properties for pub fields
    if let syn::Fields::Named(fs) = &mut s.fields {
        for f in fs.named.iter_mut() {
            let fo = Opts::from_attrs(&mut f.attrs)?;
            check(&fo, FIELD_OPTS, "a field")?;
            if !matches!(f.vis, syn::Visibility::Public(_)) || fo.has("skip") { continue }
            let fname = f.ident.clone().unwrap();
            let js = fo.get("js_name").unwrap_or(fname.to_string().trim_start_matches("r#").to_string());
            let ft = &f.ty;
            let value = if fo.has("getter_with_clone") || o.has("getter_with_clone") { quote!(::core::clone::Clone::clone(&this.#fname)) } else { quote!(#rt::copy(&this.#fname)) };
            let at = lit(&format!("{class}.{js}"));
            let gd = descriptor("getter", &class, &js, &[], &[], &ts(ft, &class));
            let gn = format_ident!("__limonite_export_{}_get_{}", ident, fname);
            out.extend(quote! {
                #[doc(hidden)]
                #[allow(non_snake_case, clippy::all)]
                #[unsafe(export_name = #gd)]
                pub fn #gn(this: ::wasm_bindgen::JsValue) -> ::wasm_bindgen::JsValue {
                    #rt::finish((move || -> ::core::result::Result<::wasm_bindgen::JsValue, ::wasm_bindgen::JsValue> {
                        let this = #rt::arg_ref::<#me>(&this, #at, "this")?;
                        #rt::ReturnJs::ret(#value)
                    })())
                }
            });
            if fo.has("readonly") { continue }
            let sd = descriptor("setter", &class, &js, &["value".into()], &[ts(ft, &class)], "void");
            let sn = format_ident!("__limonite_export_{}_set_{}", ident, fname);
            out.extend(quote! {
                #[doc(hidden)]
                #[allow(non_snake_case, clippy::all)]
                #[unsafe(export_name = #sd)]
                pub fn #sn(this: ::wasm_bindgen::JsValue, value: ::wasm_bindgen::JsValue) -> ::wasm_bindgen::JsValue {
                    #rt::finish((move || -> ::core::result::Result<::wasm_bindgen::JsValue, ::wasm_bindgen::JsValue> {
                        let value = #rt::arg::<#ft>(value, #at, "value")?;
                        let mut this = #rt::arg_mut::<#me>(&this, #at, "this")?;
                        this.#fname = value;
                        ::core::result::Result::Ok(::wasm_bindgen::JsValue::undefined())
                    })())
                }
            });
        }
    }
    // the class (its result type names the struct, for the backend); and `[Symbol.dispose]()`, which the backend keeps
    // only when dropping the value does something a program can see (a user Drop, an Rc count)
    let marker = descriptor("class", &class, &class, &[], &[], "void");
    let mn = format_ident!("__limonite_export_{}", ident);
    let dd = descriptor("dispose", &class, "[Symbol.dispose]", &[], &[], "void");
    let dn = format_ident!("__limonite_export_{}_dispose", ident);
    let at = lit(&format!("{class}.prototype[Symbol.dispose]"));
    Ok(quote! {
        #s
        #[doc(hidden)]
        #[allow(non_snake_case)]
        #[unsafe(export_name = #marker)]
        pub fn #mn() -> ::core::marker::PhantomData<#ident> { ::core::marker::PhantomData }
        #[doc(hidden)]
        #[allow(non_snake_case, clippy::all)]
        #[unsafe(export_name = #dd)]
        pub fn #dn(this: ::wasm_bindgen::JsValue) -> ::wasm_bindgen::JsValue {
            #rt::finish((move || -> ::core::result::Result<::wasm_bindgen::JsValue, ::wasm_bindgen::JsValue> {
                ::core::mem::drop(#rt::arg::<#ident>(this, #at, "this")?);
                ::core::result::Result::Ok(::wasm_bindgen::JsValue::undefined())
            })())
        }
        impl #rt::FromJs for #ident { fn from_js(v: ::wasm_bindgen::JsValue) -> ::core::result::Result<Self, #rt::ArgErr> { #rt::take::<#ident>(&v, #cl) } }
        impl #rt::RefFromJs for #ident { type Anchor = ::core::cell::Ref<'static, #ident>; fn ref_from_js(v: &::wasm_bindgen::JsValue) -> ::core::result::Result<Self::Anchor, #rt::ArgErr> { #rt::borrow::<#ident>(v, #cl) } }
        impl #rt::RefMutFromJs for #ident { type Anchor = ::core::cell::RefMut<'static, #ident>; fn ref_mut_from_js(v: &::wasm_bindgen::JsValue) -> ::core::result::Result<Self::Anchor, #rt::ArgErr> { #rt::borrow_mut::<#ident>(v, #cl) } }
        impl #rt::IntoJs for #ident { fn into_js(self) -> ::wasm_bindgen::JsValue { #rt::wrap(self, #cl) } }
        impl ::core::convert::From<#ident> for ::wasm_bindgen::JsValue { fn from(v: #ident) -> ::wasm_bindgen::JsValue { #rt::wrap(v, #cl) } }
        #out
    })
}

/// `#[wasm_bindgen] impl S { .. }`: its `pub` functions as the class's constructor, methods, static methods,
/// getters and setters
pub fn implementation(o: Opts, mut i: syn::ItemImpl) -> syn::Result<TokenStream> {
    check(&o, &["js_class", "js_name"], "an impl block")?;
    if let Some((_, p, _)) = &i.trait_ { return err(p.segments.last().map(|s| s.ident.span()).unwrap_or(Span::call_site()), "an impl of a trait cannot be exported (only inherent impls)") }
    not_generic(&i.generics, "impl block")?;
    let me = (*i.self_ty).clone();
    let class = o.get("js_class").or_else(|| last(&me).map(|x| x.0)).ok_or_else(|| syn::Error::new_spanned(&me, "limonite: an exported impl is for a named struct"))?;
    let tyname = last(&me).map(|x| x.0).unwrap_or_default();
    let mut wrappers = TokenStream::new();
    for item in i.items.iter_mut() {
        let syn::ImplItem::Fn(f) = item else { continue };
        let fo = Opts::from_attrs(&mut f.attrs)?;
        check(&fo, FN_OPTS, "a method")?;
        if !matches!(f.vis, syn::Visibility::Public(_)) || fo.has("skip") { continue }
        not_generic(&f.sig.generics, "method")?;
        let (recv, args) = arguments(&f.sig)?;
        let ident = f.sig.ident.clone();
        let name = ident.to_string();
        let (kind, js) = if fo.has("constructor") {
            if recv.is_some() { return err(ident.span(), "a constructor takes no self") }
            ("ctor", class.clone())
        } else if fo.has("getter") {
            if recv.is_none() || !args.is_empty() { return err(ident.span(), "a getter takes only self") }
            ("getter", fo.get("getter").or(fo.get("js_name")).unwrap_or(name.clone()))
        } else if fo.has("setter") {
            if recv.is_none() || args.len() != 1 { return err(ident.span(), "a setter takes self and one value") }
            ("setter", fo.get("setter").or(fo.get("js_name")).unwrap_or(name.strip_prefix("set_").unwrap_or(&name).to_string()))
        } else if recv.is_some() { ("method", fo.get("js_name").unwrap_or(name.clone())) } else { ("static", fo.get("js_name").unwrap_or(name.clone())) };
        let at = match kind { "ctor" => format!("new {class}"), "static" => format!("{class}.{js}"), _ => format!("{class}.prototype.{js}") };
        let w = Wrapper { kind, class: &class, js, rust: format_ident!("__limonite_export_{}_{}", tyname, ident), at, recv, args, ret: ret(&f.sig), is_async: f.sig.asyncness.is_some(), call: quote!(<#me>::#ident), me: Some(&me) };
        wrappers.extend(w.emit()?);
    }
    Ok(quote! { #i #wrappers })
}

/// `#[wasm_bindgen] enum E { A, B = 5 }`: crosses as its number; JS gets `E` as a frozen object of the names and
/// numbers both ways, as in wasm-bindgen
pub fn number_enum(o: Opts, e: syn::ItemEnum) -> syn::Result<TokenStream> {
    check(&o, &["js_name", "skip_typescript"], "an enum")?;
    let ident = e.ident.clone();
    let js = o.get("js_name").unwrap_or(ident.to_string());
    let mut next: i64 = 0;
    let mut vs: Vec<(syn::Ident, i64)> = vec![];
    for v in &e.variants {
        if !matches!(v.fields, syn::Fields::Unit) { return err(v.ident.span(), "an exported enum has variants without fields (one with fields would be a class)") }
        if let Some((_, x)) = &v.discriminant {
            next = match x {
                syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Int(i), .. }) => i.base10_parse()?,
                syn::Expr::Unary(syn::ExprUnary { op: syn::UnOp::Neg(_), expr, .. }) => match &**expr { syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Int(i), .. }) => -i.base10_parse::<i64>()?, _ => return err(v.ident.span(), "an exported enum's values are integer literals") },
                _ => return err(v.ident.span(), "an exported enum's values are integer literals"),
            };
        }
        vs.push((v.ident.clone(), next));
        next += 1;
    }
    let rt = quote!(::wasm_bindgen::__rt);
    let names: Vec<&syn::Ident> = vs.iter().map(|v| &v.0).collect();
    let nums: Vec<f64> = vs.iter().map(|v| v.1 as f64).collect();
    let list = vs.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>();
    let what = lit(&format!("{js} ({})", vs.iter().map(|v| v.1.to_string()).collect::<Vec<_>>().join(", ")));
    let d = descriptor("enum", "", &js, &list, &[], "void");
    let mn = format_ident!("__limonite_export_{}", ident);
    Ok(quote! {
        #e
        #[doc(hidden)]
        #[allow(non_snake_case)]
        #[unsafe(export_name = #d)]
        pub fn #mn() {}
        impl #rt::FromJs for #ident {
            fn from_js(v: ::wasm_bindgen::JsValue) -> ::core::result::Result<Self, #rt::ArgErr> {
                match v.as_f64() { #(::core::option::Option::Some(x) if x == #nums => ::core::result::Result::Ok(#ident::#names),)* _ => ::core::result::Result::Err(#rt::ArgErr::expected(#what)) }
            }
        }
        impl #rt::IntoJs for #ident { fn into_js(self) -> ::wasm_bindgen::JsValue { ::wasm_bindgen::JsValue::from_f64(match self { #(#ident::#names => #nums,)* }) } }
        impl ::core::convert::From<#ident> for ::wasm_bindgen::JsValue { fn from(v: #ident) -> ::wasm_bindgen::JsValue { #rt::IntoJs::into_js(v) } }
    })
}
