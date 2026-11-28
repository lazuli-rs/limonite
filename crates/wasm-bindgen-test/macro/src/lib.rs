//! `#[wasm_bindgen_test]` as `#[test]` (arguments such as `unsupported = test` are ignored); an `async` one is driven
//! by `wasm_bindgen_test::__limonite::block_on`. The attribute is named by
//! its full path: crates import this macro *as* `test` (`use wasm_bindgen_test::wasm_bindgen_test as test`).
use proc_macro::{TokenStream, TokenTree};

const TEST: &str = "#[::core::prelude::v1::test]";

#[proc_macro_attribute]
pub fn wasm_bindgen_test(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let toks: Vec<TokenTree> = item.clone().into_iter().collect();
    let is_async = toks.iter().any(|t| matches!(t, TokenTree::Ident(i) if i.to_string() == "async"));
    let name = toks.iter().skip_while(|t| !matches!(t, TokenTree::Ident(i) if i.to_string() == "fn")).nth(1).map(|t| t.to_string());
    // a test binary with its own `main` (`harness = false`) runs that main
    if name.as_deref() == Some("main") { return item }
    if !is_async {
        let mut out: TokenStream = TEST.parse().unwrap();
        out.extend(item);
        return out;
    }
    // async: the function keeps its body under another name, and a #[test] of the original name drives it
    let n = name.unwrap_or_default();
    let mut renamed = false;
    let mut prev_fn = false;
    let body: TokenStream = item.into_iter().map(|t| {
        let t = match &t { TokenTree::Ident(i) if prev_fn && !renamed => { renamed = true; TokenTree::Ident(proc_macro::Ident::new(&format!("__limonite_async_{n}"), i.span())) } _ => t };
        prev_fn = matches!(&t, TokenTree::Ident(i) if i.to_string() == "fn");
        t
    }).collect();
    let mut out: TokenStream = "#[allow(dead_code)]".parse().unwrap();
    out.extend(body);
    out.extend(format!("{TEST} fn {n}() -> impl ::std::process::Termination {{ ::wasm_bindgen_test::__limonite::block_on(__limonite_async_{n}()) }}").parse::<TokenStream>().unwrap());
    out
}
