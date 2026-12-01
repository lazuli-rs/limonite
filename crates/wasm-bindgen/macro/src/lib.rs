//! `#[wasm_bindgen]` for limonite. Exported items stay ordinary items (the JS module exports what the program
//! reaches). An `extern` block of JS imports is translated into functions that call the backend's `js:` imports (see
//! compiler/src/imports.rs): each imported function gets a body calling a JS expression (`$0.getElementById($1)`), and
//! each imported type becomes a newtype over `JsValue`. An attribute this does not handle is a compile error that names
//! it, rather than code that does something else.
use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{format_ident, quote};
use std::collections::HashMap;
use syn::{FnArg, ForeignItem, ItemForeignMod, Pat, ReturnType, Type};

#[proc_macro_attribute]
pub fn wasm_bindgen(attr: proc_macro::TokenStream, item: proc_macro::TokenStream) -> proc_macro::TokenStream {
    match syn::parse::<ItemForeignMod>(item.clone()) {
        Ok(m) => match foreign(Opts::parse(attr.into()), m) { Ok(t) => t.into(), Err(e) => e.to_compile_error().into() },
        Err(_) => match syn::parse::<syn::Item>(item.clone()) {
            // `enum AlignSetting { Start = "start", .. }`: crosses to JS as its strings
            Ok(syn::Item::Enum(e)) if e.variants.iter().any(|v| matches!(&v.discriminant, Some((_, syn::Expr::Lit(l))) if matches!(l.lit, syn::Lit::Str(_)))) => string_enum(e).into(),
            // exports (compiler/src/exports.rs)
            Ok(syn::Item::Fn(f)) => done(export::function(Opts::parse(attr.into()), f)),
            Ok(syn::Item::Struct(s)) => done(export::structure(Opts::parse(attr.into()), s)),
            Ok(syn::Item::Impl(i)) => done(export::implementation(Opts::parse(attr.into()), i)),
            Ok(syn::Item::Enum(e)) => done(export::number_enum(Opts::parse(attr.into()), e)),
            _ => item,
        },
    }
}
fn done(r: syn::Result<TokenStream>) -> proc_macro::TokenStream { match r { Ok(t) => t.into(), Err(e) => e.to_compile_error().into() } }

mod export;

/// The arguments of one `#[wasm_bindgen(...)]`: `name`, `name = value` (a path, a string or a list of strings).
#[derive(Default, Clone)]
struct Opts(Vec<(String, Option<String>, Span)>);
impl Opts {
    fn parse(t: TokenStream) -> Opts {
        let mut out = vec![];
        let toks: Vec<TokenTree> = t.into_iter().collect();
        for part in toks.split(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == ',')) {
            if part.is_empty() { continue }
            let name = part[0].to_string();
            let span = part[0].span();
            let value = if part.len() > 2 && matches!(&part[1], TokenTree::Punct(p) if p.as_char() == '=') && name == "is_type_of" {
                // (an expression, `JsValue::is_string` or `|_| false`: its tokens as written)
                Some(part[2..].iter().cloned().collect::<TokenStream>().to_string())
            } else if part.len() > 2 && matches!(&part[1], TokenTree::Punct(p) if p.as_char() == '=') {
                Some(part[2..].iter().map(|t| match t {
                    TokenTree::Literal(l) => { let s = l.to_string(); s.trim_matches('"').to_string() }
                    // `js_namespace = ["a", "b"]`
                    TokenTree::Group(g) => g.stream().into_iter().filter_map(|t| if let TokenTree::Literal(l) = t { Some(l.to_string().trim_matches('"').to_string()) } else { None }).collect::<Vec<_>>().join("."),
                    t => t.to_string(),
                }).collect::<String>())
            } else { None };
            out.push((name, value, span));
        }
        Opts(out)
    }
    fn has(&self, n: &str) -> bool { self.0.iter().any(|x| x.0 == n) }
    fn get(&self, n: &str) -> Option<String> { self.0.iter().find(|x| x.0 == n).and_then(|x| x.1.clone()) }
    fn all(&self, n: &str) -> Vec<String> { self.0.iter().filter(|x| x.0 == n).filter_map(|x| x.1.clone()).collect() }
    fn from_attrs(attrs: &mut Vec<syn::Attribute>) -> syn::Result<Opts> {
        let mut o = Opts::default();
        let mut keep = vec![];
        for a in attrs.drain(..) {
            if a.path().is_ident("wasm_bindgen") {
                if let syn::Meta::List(l) = &a.meta { o.0.extend(Opts::parse(l.tokens.clone()).0) }
            } else { keep.push(a) }
        }
        *attrs = keep;
        Ok(o)
    }
}

/// Options this translation knows, and those that only matter to wasm-bindgen's own JS glue or TypeScript
const KNOWN: &[&str] = &["variadic", "method", "getter", "setter", "constructor", "static_method_of", "js_namespace", "js_name", "js_class", "catch", "extends", "structural", "final", "typescript_type", "indexing_getter", "indexing_setter", "indexing_deleter", "thread_local", "thread_local_v2", "is_type_of", "skip_typescript", "unchecked_return_type", "unchecked_param_type", "no_deref", "vendor_prefix", "module", "raw_module", "js_sys", "wasm_bindgen", "readonly"];

fn foreign(block: Opts, m: ItemForeignMod) -> syn::Result<TokenStream> {
    for (n, _, s) in &block.0 { if !KNOWN.contains(&n.as_str()) || n == "inline_js" { return Err(syn::Error::new(*s, format!("limonite: `#[wasm_bindgen({n})]` on an extern block is not supported yet"))) } }
    let module = block.get("module").or(block.get("raw_module"));
    let block_ns = block.get("js_namespace");
    // the JS name of each type declared in this block, for constructors and static methods
    let mut js_names: HashMap<String, String> = HashMap::new();
    for it in &m.items {
        if let ForeignItem::Type(t) = it {
            let mut attrs = t.attrs.clone();
            let o = Opts::from_attrs(&mut attrs)?;
            let ns = o.get("js_namespace").or(block_ns.clone());
            let base = o.get("js_name").unwrap_or(t.ident.to_string());
            js_names.insert(t.ident.to_string(), match ns { Some(n) => format!("{n}.{base}"), None => base });
        }
    }
    // a name in JS: imported from the block's module, else a global. JS's own globals are written as they are (the
    // backend renames Rust types that would shadow them); other globals (the DOM's `Node`, `Element`) through
    // `globalThis`, as a Rust type of the same name may be in scope
    let global = |name: &str| -> String {
        let (first, rest) = name.split_once('.').map(|(a, b)| (a, format!(".{b}"))).unwrap_or((name, String::new()));
        match &module {
            Some(m) => format!("{{{m}#{first}}}{rest}"),
            None if ECMASCRIPT.contains(&first) => name.to_string(),
            None => format!("globalThis.{name}"),
        }
    };
    let mut out = TokenStream::new();
    // type parameters of the generic types declared here, for the impl blocks of their methods
    let mut generic_types: HashMap<String, Vec<String>> = HashMap::new();
    for it in &m.items { if let ForeignItem::Type(t) = it { generic_types.insert(t.ident.to_string(), t.generics.type_params().map(|p| p.ident.to_string()).collect()); } }
    for it in m.items {
        match it {
            ForeignItem::Type(mut t) => {
                let o = Opts::from_attrs(&mut t.attrs)?;
                let ident = &t.ident;
                let vis = &t.vis;
                let attrs = &t.attrs;
                // `type Array<T = JsValue>;`: the parameters only say what the JS value holds
                let decl = &t.generics;
                let (ig, tg, _) = t.generics.split_for_impl();
                let params: Vec<&syn::Ident> = t.generics.type_params().map(|p| &p.ident).collect();
                let marker = if params.is_empty() { quote!() } else { quote!(, _t: ::core::marker::PhantomData<fn() -> (#(#params,)*)>) };
                let marker_init = if params.is_empty() { quote!() } else { quote!(, _t: ::core::marker::PhantomData) };
                let js = global(&js_names[&ident.to_string()]);
                // an interface with no constructor at run time (a dictionary type) is never an instance
                let check = lit(&format!("js:= typeof {js} === \"function\" && $0 instanceof {js}"));
                // `is_type_of = path`: the check for `dyn_into` and arguments, when instanceof is not it (a JS string,
                // a primitive, is a `JsString` but not `instanceof String`)
                // (a path, `JsValue::is_string`, or a closure, web-sys's `|_| false` for an interface with no constructor at
                // run time)
                let is_type_of = match o.get("is_type_of") { Some(f) => { let f: syn::Expr = syn::parse_str(&f)?; quote! { fn is_type_of(val: &::wasm_bindgen::JsValue) -> bool { (#f)(val) } } } None => quote!() };
                let extends: Vec<syn::Path> = o.all("extends").iter().map(|e| syn::parse_str(e)).collect::<syn::Result<_>>()?;
                let deref = match (extends.first(), o.has("no_deref")) {
                    (Some(p), false) => quote! { impl #ig ::core::ops::Deref for #ident #tg { type Target = #p; fn deref(&self) -> &#p { ::wasm_bindgen::JsCast::unchecked_ref(self) } } },
                    _ => quote! { impl #ig ::core::ops::Deref for #ident #tg { type Target = ::wasm_bindgen::JsValue; fn deref(&self) -> &::wasm_bindgen::JsValue { &self.obj } } },
                };
                let ups = extends.iter().map(|p| quote! {
                    impl #ig ::core::convert::From<#ident #tg> for #p { fn from(v: #ident #tg) -> #p { ::wasm_bindgen::JsCast::unchecked_into(v) } }
                    impl #ig ::core::convert::AsRef<#p> for #ident #tg { fn as_ref(&self) -> &#p { ::wasm_bindgen::JsCast::unchecked_ref(self) } }
                });
                // derives other than these would need the parameters to implement them too
                let derives_clone = attrs.iter().any(|a| a.path().is_ident("derive") && quote!(#a).to_string().contains("Clone"));
                let (attrs, manual): (Vec<&syn::Attribute>, TokenStream) = if params.is_empty() || !derives_clone { (attrs.iter().collect(), quote!()) } else {
                    (attrs.iter().filter(|a| !a.path().is_ident("derive")).collect(), quote! {
                        impl #ig ::core::clone::Clone for #ident #tg { fn clone(&self) -> Self { #ident { obj: self.obj.clone() #marker_init } } }
                        impl #ig ::core::fmt::Debug for #ident #tg { fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result { ::core::fmt::Debug::fmt(&self.obj, f) } }
                        impl #ig ::core::cmp::PartialEq for #ident #tg { fn eq(&self, o: &Self) -> bool { self.obj == o.obj } }
                        impl #ig ::core::cmp::Eq for #ident #tg {}
                    })
                };
                out.extend(quote! {
                    #[repr(transparent)]
                    #(#attrs)*
                    #vis struct #ident #decl { obj: ::wasm_bindgen::JsValue #marker }
                    #manual
                    impl #ig ::core::convert::AsRef<::wasm_bindgen::JsValue> for #ident #tg { fn as_ref(&self) -> &::wasm_bindgen::JsValue { &self.obj } }
                    impl #ig ::core::convert::AsRef<#ident #tg> for #ident #tg { fn as_ref(&self) -> &#ident #tg { self } }
                    impl #ig ::core::convert::From<#ident #tg> for ::wasm_bindgen::JsValue { fn from(v: #ident #tg) -> ::wasm_bindgen::JsValue { v.obj } }
                    impl #ig ::core::convert::From<::wasm_bindgen::JsValue> for #ident #tg { fn from(obj: ::wasm_bindgen::JsValue) -> Self { #ident { obj #marker_init } } }
                    impl #ig ::wasm_bindgen::JsCast for #ident #tg {
                        fn instanceof(val: &::wasm_bindgen::JsValue) -> bool {
                            unsafe extern "C" { #[link_name = #check] fn __limonite_is(v: &::wasm_bindgen::JsValue) -> bool; }
                            unsafe { __limonite_is(val) }
                        }
                        #is_type_of
                        fn unchecked_from_js(obj: ::wasm_bindgen::JsValue) -> Self { #ident { obj #marker_init } }
                        fn unchecked_from_js_ref(val: &::wasm_bindgen::JsValue) -> &Self { unsafe { &*(val as *const ::wasm_bindgen::JsValue as *const Self) } }
                    }
                    #deref
                    #(#ups)*
                    impl #ig ::wasm_bindgen::JsArg for #ident #tg { fn __limonite_to_js(self) -> ::wasm_bindgen::JsValue { self.obj } }
                    impl #ig ::wasm_bindgen::JsReturn for #ident #tg { fn __limonite_from_js(obj: ::wasm_bindgen::JsValue) -> Self { #ident { obj #marker_init } } }
                });
            }
            ForeignItem::Fn(mut f) => {
                let o = Opts::from_attrs(&mut f.attrs)?;
                for (n, _, s) in &o.0 { if !KNOWN.contains(&n.as_str()) { return Err(syn::Error::new(*s, format!("limonite: `#[wasm_bindgen({n})]` is not supported yet"))) } }
                out.extend(function(&o, f, &js_names, &block_ns, &global, &generic_types)?);
            }
            ForeignItem::Static(mut s) => {
                let o = Opts::from_attrs(&mut s.attrs)?;
                let name = o.get("js_name").unwrap_or(s.ident.to_string());
                let ns = o.get("js_namespace").or(block_ns.clone());
                let js = global(&match ns { Some(n) => format!("{n}.{name}"), None => name });
                let (ident, ty, vis, attrs) = (&s.ident, &s.ty, &s.vis, &s.attrs);
                let js_lit = lit(&format!("js:= {js}"));
                out.extend(quote! {
                    #(#attrs)*
                    #vis static #ident: ::wasm_bindgen::JsThreadLocal<#ty> = ::wasm_bindgen::JsThreadLocal { __init: {
                        fn __limonite_get() -> #ty { unsafe extern "C" { #[link_name = #js_lit] fn __limonite_static() -> #ty; } unsafe { __limonite_static() } }
                        __limonite_get
                    } };
                });
            }
            other => return Err(syn::Error::new_spanned(other, "limonite: this item in a #[wasm_bindgen] extern block is not supported yet")),
        }
    }
    Ok(out)
}

fn function(o: &Opts, f: syn::ForeignItemFn, js_names: &HashMap<String, String>, block_ns: &Option<String>, global: &dyn Fn(&str) -> String, generic_types: &HashMap<String, Vec<String>>) -> syn::Result<TokenStream> {
    let sig = &f.sig;
    let name = o.get("js_name").unwrap_or(sig.ident.to_string());
    let args: Vec<(syn::Ident, Type)> = sig.inputs.iter().enumerate().map(|(i, a)| match a {
        FnArg::Typed(p) => (match &*p.pat { Pat::Ident(x) if x.ident != "self" => x.ident.clone(), _ => format_ident!("a{i}") }, (*p.ty).clone()),
        FnArg::Receiver(_) => (format_ident!("this"), syn::parse_quote!(&::wasm_bindgen::JsValue)),
    }).collect();
    let n = args.len();
    // `variadic`: the last argument is a JS array whose elements are passed one by one
    let variadic = o.has("variadic");
    let list = |from: usize| (from..n).map(|i| if variadic && i + 1 == n { format!("...${i}") } else { format!("${i}") }).collect::<Vec<_>>().join(", ");
    let class_of = |rust: &str| -> String { js_names.get(rust).cloned().unwrap_or(rust.to_string()) };
    let ret_inner = |t: &Type| -> Option<String> {
        // `Foo`, `Result<Foo, JsValue>`: the type constructed
        let Type::Path(p) = t else { return None };
        let last = p.path.segments.last()?;
        if last.ident == "Result" || last.ident == "Option" { if let syn::PathArguments::AngleBracketed(a) = &last.arguments { if let Some(syn::GenericArgument::Type(t)) = a.args.first() { if let Type::Path(q) = t { return q.path.segments.last().map(|s| s.ident.to_string()) } } } }
        Some(last.ident.to_string())
    };
    let ret_ty: Option<Type> = match &sig.output { ReturnType::Default => None, ReturnType::Type(_, t) => Some((**t).clone()) };
    let expr = if o.has("indexing_getter") { "$0[$1]".to_string() }
        else if o.has("indexing_setter") { "($0[$1] = $2, undefined)".to_string() }
        else if o.has("indexing_deleter") { "(delete $0[$1], undefined)".to_string() }
        else if o.has("constructor") {
            let cls = o.get("js_class").map(|c| js_names.iter().find(|(_, v)| v.rsplit('.').next() == Some(c.as_str())).map(|x| x.1.clone()).unwrap_or(c))
                .or_else(|| ret_ty.as_ref().and_then(ret_inner).map(|r| class_of(&r))).ok_or_else(|| syn::Error::new_spanned(&sig.ident, "limonite: a constructor needs a return type"))?;
            format!("new {}({})", global(&cls), list(0))
        } else if o.has("method") {
            if n == 0 { return Err(syn::Error::new_spanned(&sig.ident, "limonite: a method needs `this`")) }
            if o.has("getter") { format!("$0.{}", o.get("getter").unwrap_or(name.clone())) }
            else if o.has("setter") { format!("($0.{} = $1, undefined)", o.get("setter").unwrap_or_else(|| o.get("js_name").unwrap_or(sig.ident.to_string().strip_prefix("set_").unwrap_or(&sig.ident.to_string()).to_string()))) }
            else { format!("$0.{name}({})", list(1)) }
        } else if let Some(cls) = o.get("static_method_of") {
            let js = global(&o.get("js_class").map(|c| { let ns = js_names.get(&cls).and_then(|v| v.rsplit_once('.').map(|x| x.0.to_string())); match ns { Some(ns) => format!("{ns}.{c}"), None => c } }).unwrap_or_else(|| class_of(&cls)));
            if o.has("getter") { format!("{js}.{}", o.get("getter").unwrap_or(name.clone())) }
            else if o.has("setter") { format!("({js}.{} = $0, undefined)", o.get("setter").unwrap_or(name.clone())) }
            else { format!("{js}.{name}({})", list(0)) }
        } else {
            let ns = o.get("js_namespace").or(block_ns.clone());
            let js = global(&match ns { Some(ns) => format!("{ns}.{name}"), None => name.clone() });
            if o.has("getter") { js } else { format!("{js}({})", list(0)) }
        };
    let (vis, attrs, ident, inputs, output) = (&f.vis, &f.attrs, &sig.ident, &sig.inputs, &sig.output);
    // methods, constructors and static methods are associated functions of their type, as in wasm-bindgen
    let strip = |t: &Type| -> Type { match t { Type::Reference(r) => (*r.elem).clone(), t => t.clone() } };
    let owner: Option<Type> = if o.has("method") { Some(strip(&args[0].1)) }
        else if let Some(c) = o.get("static_method_of") { Some(syn::parse_str(&c)?) }
        else if o.has("constructor") { ret_ty.as_ref().and_then(ret_inner).map(|r| syn::parse_str::<Type>(&r)).transpose()? }
        else { None };
    // `this: &Array<T>` on `type Array<T>`: `impl<T> Array<T>`
    let owner_params: Vec<syn::Ident> = match &owner {
        Some(Type::Path(p)) => { let last = p.path.segments.last().unwrap(); let declared = generic_types.get(&last.ident.to_string()).cloned().unwrap_or_default();
            match &last.arguments { syn::PathArguments::AngleBracketed(a) => a.args.iter().filter_map(|g| if let syn::GenericArgument::Type(Type::Path(t)) = g { t.path.get_ident().filter(|i| declared.contains(&i.to_string())).cloned() } else { None }).collect(), _ => vec![] } }
        _ => vec![],
    };
    // an extern declaration cannot use those parameters: types that mention one cross as JsValue (every JS type here
    // is a newtype over it) and are converted on the Rust side
    let mentions = |t: &Type| -> bool { let s = quote!(#t).to_string(); owner_params.iter().any(|p| s.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == p.to_string())) };
    let names: Vec<syn::Ident> = args.iter().map(|a| a.0.clone()).collect();
    // what crosses as a plain JsValue: types that mention the owner's parameters, and named types (imported types,
    // string enums, `Clamped`) given by value or returned, converted by `JsArg`/`JsReturn`
    let erase = |t: &Type| mentions(t) || by_trait(t) || option_by_trait(t).is_some();
    let tys: Vec<Type> = args.iter().map(|a| if erase(&a.1) { if matches!(a.1, Type::Reference(_)) { syn::parse_quote!(&::wasm_bindgen::JsValue) } else { syn::parse_quote!(::wasm_bindgen::JsValue) } } else { a.1.clone() }).collect();
    let pass: Vec<TokenStream> = args.iter().map(|(n, t)| {
        if matches!(t, Type::Reference(_)) && mentions(t) { quote!(::core::convert::AsRef::<::wasm_bindgen::JsValue>::as_ref(#n)) }
        else if mentions(t) { quote!(::core::convert::Into::<::wasm_bindgen::JsValue>::into(#n)) }
        else if by_trait(t) { quote!(::wasm_bindgen::JsArg::__limonite_to_js(#n)) }
        else if option_by_trait(t).is_some() { quote!(match #n { ::core::option::Option::Some(v) => ::wasm_bindgen::JsArg::__limonite_to_js(v), ::core::option::Option::None => ::wasm_bindgen::JsValue::undefined() }) }
        else if mentions(t) { quote!(::core::convert::Into::<::wasm_bindgen::JsValue>::into(#n)) }
        else { quote!(#n) }
    }).collect();
    // a JsValue from JS as the declared type
    let back = |t: &Type, v: TokenStream| -> TokenStream {
        if mentions(t) { quote!(::wasm_bindgen::JsCast::unchecked_from_js(#v)) }
        else if let Some(_) = option_by_trait(t) { quote!({ let v = #v; if v.is_null_or_undefined() { ::core::option::Option::None } else { ::core::option::Option::Some(::wasm_bindgen::JsReturn::__limonite_from_js(v)) } }) }
        else if by_trait(t) { quote!(::wasm_bindgen::JsReturn::__limonite_from_js(#v)) }
        else { quote!(::wasm_bindgen::JsCast::unchecked_from_js(#v)) }
    };
    let ret_erased = ret_ty.as_ref().is_some_and(|t| erase(t)) && !o.has("catch");
    let import_output = if ret_erased { quote!(-> ::wasm_bindgen::JsValue) } else { quote!(#output) };
    let body = if o.has("catch") {
        // the call inside a JS try: `{ ok, v }`, then Ok(v) or Err(v)
        let wrapped = lit(&format!("js:= (() => {{ try {{ return {{ ok: true, v: {expr} }}; }} catch (e) {{ return {{ ok: false, v: e }}; }} }})()"));
        let ok_ty = match &ret_ty { Some(Type::Path(p)) => match &p.path.segments.last().unwrap().arguments { syn::PathArguments::AngleBracketed(a) => match a.args.first() { Some(syn::GenericArgument::Type(t)) => t.clone(), _ => syn::parse_quote!(()) }, _ => syn::parse_quote!(()) }, _ => return Err(syn::Error::new_spanned(ident, "limonite: `catch` needs a Result return type")) };
        let unit = matches!(&ok_ty, Type::Tuple(t) if t.elems.is_empty());
        let ok_erased = erase(&ok_ty);
        let value = if unit { quote!(()) } else if ok_erased { back(&ok_ty, quote!(unsafe { __limonite_value(&r) })) } else { quote!(unsafe { __limonite_value(&r) }) };
        let value_ty = if ok_erased { quote!(::wasm_bindgen::JsValue) } else { quote!(#ok_ty) };
        quote! {
            unsafe extern "C" {
                #[link_name = #wrapped] fn __limonite_import(#(#names: #tys),*) -> ::wasm_bindgen::JsValue;
                #[link_name = "js:get.ok"] fn __limonite_ok(r: &::wasm_bindgen::JsValue) -> bool;
                #[link_name = "js:get.v"] fn __limonite_value(r: &::wasm_bindgen::JsValue) -> #value_ty;
                #[link_name = "js:get.v"] fn __limonite_error(r: &::wasm_bindgen::JsValue) -> ::wasm_bindgen::JsValue;
            }
            let r = unsafe { __limonite_import(#(#pass),*) };
            if unsafe { __limonite_ok(&r) } { Ok(#value) } else { Err(unsafe { __limonite_error(&r) }) }
        }
    } else {
        let expr_lit = lit(&format!("js:= {expr}"));
        let call = if ret_erased { back(ret_ty.as_ref().unwrap(), quote!(unsafe { __limonite_import(#(#pass),*) })) } else { quote!(unsafe { __limonite_import(#(#pass),*) }) };
        quote! {
            unsafe extern "C" { #[link_name = #expr_lit] fn __limonite_import(#(#names: #tys),*) #import_output; }
            #call
        }
    };
    let generics = &sig.generics;
    let unsafety = &sig.unsafety;
    let Some(owner) = owner else {
        return Ok(quote! {
            #(#attrs)*
            #[allow(clashing_extern_declarations, improper_ctypes)]
            #vis #unsafety fn #ident #generics (#inputs) #output { #body }
        });
    };
    let (params, body) = if o.has("method") {
        // `this: &T` becomes `&self`; the import still takes it first
        let first = &args[0].0;
        let recv = match &args[0].1 { Type::Reference(r) if r.mutability.is_some() => quote!(&mut self), _ => quote!(&self) };
        let rest = args[1..].iter().map(|(n, t)| quote!(#n: #t));
        (quote!(#recv, #(#rest),*), quote! { let #first = self; #body })
    } else { (quote!(#inputs), body) };
    let impl_generics = if owner_params.is_empty() { quote!() } else { quote!(<#(#owner_params: ::wasm_bindgen::JsCast),*>) };
    Ok(quote! {
        impl #impl_generics #owner {
            #(#attrs)*
            #[allow(clashing_extern_declarations, improper_ctypes)]
            #vis #unsafety fn #ident #generics (#params) #output { #body }
        }
    })
}

/// JS's own global names (ECMAScript), plus the runtime-provided ones every host has
const ECMASCRIPT: &[&str] = &["Object", "Function", "Array", "Number", "BigInt", "Boolean", "String", "Symbol", "Math", "JSON", "Date", "RegExp", "Error", "RangeError", "TypeError", "SyntaxError", "ReferenceError", "EvalError", "URIError", "AggregateError", "Map", "Set", "WeakMap", "WeakSet", "WeakRef", "FinalizationRegistry", "Promise", "Proxy", "Reflect", "ArrayBuffer", "SharedArrayBuffer", "DataView", "Atomics", "Int8Array", "Uint8Array", "Uint8ClampedArray", "Int16Array", "Uint16Array", "Int32Array", "Uint32Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array", "Intl", "Iterator", "WebAssembly", "console", "globalThis", "queueMicrotask", "setTimeout", "clearTimeout", "setInterval", "clearInterval", "structuredClone", "isNaN", "isFinite", "parseInt", "parseFloat", "encodeURIComponent", "decodeURIComponent", "encodeURI", "decodeURI"];
fn lit(s: &str) -> syn::LitStr { syn::LitStr::new(s, Span::call_site()) }

/// A string enum: a Rust enum (plus a hidden `__Invalid` for strings JS gives that it does not list, as in
/// wasm-bindgen), `from_str`/`to_str`, and the conversions to and from the JS string.
fn string_enum(mut e: syn::ItemEnum) -> TokenStream {
    let mut names = vec![];
    for v in e.variants.iter_mut() {
        let Some((_, syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }))) = v.discriminant.take() else { continue };
        names.push((v.ident.clone(), s.value()));
    }
    e.attrs.retain(|a| !a.path().is_ident("wasm_bindgen"));
    e.variants.push(syn::parse_quote!(#[doc(hidden)] __Invalid));
    let ident = &e.ident;
    let (vs, ss): (Vec<_>, Vec<_>) = names.iter().cloned().unzip();
    quote! {
        #e
        impl #ident {
            pub fn from_str(s: &str) -> ::core::option::Option<#ident> { match s { #(#ss => ::core::option::Option::Some(#ident::#vs),)* _ => ::core::option::Option::None } }
            pub fn to_str(&self) -> &'static str { match self { #(#ident::#vs => #ss,)* #ident::__Invalid => "" } }
            #[doc(hidden)]
            pub fn from_js_value(v: &::wasm_bindgen::JsValue) -> ::core::option::Option<#ident> { v.as_string().and_then(|s| #ident::from_str(&s)) }
        }
        impl ::core::convert::From<#ident> for ::wasm_bindgen::JsValue { fn from(v: #ident) -> ::wasm_bindgen::JsValue { ::wasm_bindgen::JsValue::from_str(v.to_str()) } }
        impl ::wasm_bindgen::JsArg for #ident { fn __limonite_to_js(self) -> ::wasm_bindgen::JsValue { ::wasm_bindgen::JsValue::from_str(self.to_str()) } }
        impl ::wasm_bindgen::JsReturn for #ident { fn __limonite_from_js(v: ::wasm_bindgen::JsValue) -> #ident { #ident::from_js_value(&v).unwrap_or(#ident::__Invalid) } }
    }
}
/// A type that crosses to JS through `JsArg`/`JsReturn`: a named type that is not a number, text, `JsValue` or one of
/// the containers the backend converts itself
fn by_trait(t: &Type) -> bool {
    let Type::Path(p) = t else { return false };
    let Some(last) = p.path.segments.last() else { return false };
    let n = last.ident.to_string();
    n.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && !matches!(n.as_str(), "String" | "JsValue" | "Vec" | "Box" | "Option" | "Result" | "Self")
}
/// `Option<T>` with T crossing by trait
fn option_by_trait(t: &Type) -> Option<Type> {
    let Type::Path(p) = t else { return None };
    let last = p.path.segments.last()?;
    if last.ident != "Option" { return None }
    let syn::PathArguments::AngleBracketed(a) = &last.arguments else { return None };
    match a.args.first() { Some(syn::GenericArgument::Type(i)) if by_trait(i) => Some(i.clone()), _ => None }
}
