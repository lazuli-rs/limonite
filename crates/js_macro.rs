//! `#[js::async_fn]`: an `async fn` that compiles to a JS `async function` returning `js::Promise<T>`.
//!
//! The function becomes a plain one that returns the Promise of an inner function. The inner function carries the body,
//! is marked `js:async` for the backend, and has each `.await` turned into `.__js_await()`, which only `js::Promise`
//! implements. rustc never sees an `async fn`, so no Rust future or executor is involved.
extern crate proc_macro;
use proc_macro::{Delimiter, Group, Ident, Spacing, Span, TokenStream, TokenTree};

fn err(msg: &str) -> TokenStream { format!("compile_error!({msg:?});").parse().unwrap() }
fn is_punct(t: &TokenTree, c: char) -> bool { matches!(t, TokenTree::Punct(p) if p.as_char() == c) }
fn is_ident(t: &TokenTree, s: &str) -> bool { matches!(t, TokenTree::Ident(i) if i.to_string() == s) }
fn stream(v: &[TokenTree]) -> TokenStream { v.iter().cloned().collect() }
fn ts(s: &str) -> TokenStream { s.parse().unwrap() }

/// splits at commas outside `<...>` (groups are single tokens already)
fn split_commas(v: &[TokenTree]) -> Vec<Vec<TokenTree>> {
    let (mut out, mut cur, mut depth) = (vec![], vec![], 0i32);
    for (i, t) in v.iter().enumerate() {
        if is_punct(t, '<') { depth += 1 }
        if is_punct(t, '>') && !(i > 0 && matches!(&v[i - 1], TokenTree::Punct(p) if p.as_char() == '-' && p.spacing() == Spacing::Joint)) { depth -= 1 }
        if is_punct(t, ',') && depth == 0 { out.push(std::mem::take(&mut cur)); continue }
        cur.push(t.clone());
    }
    if !cur.is_empty() { out.push(cur) }
    out
}

/// `.await` -> `.__js_await()`, everywhere in the body
fn rewrite(ts: TokenStream) -> TokenStream {
    let v: Vec<TokenTree> = ts.into_iter().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < v.len() {
        if is_punct(&v[i], '.') && v.get(i + 1).is_some_and(|t| is_ident(t, "await")) {
            let sp = match &v[i + 1] { TokenTree::Ident(x) => x.span(), _ => Span::call_site() };
            out.push(v[i].clone());
            out.push(TokenTree::Ident(Ident::new("__js_await", sp)));
            out.push(TokenTree::Group(Group::new(Delimiter::Parenthesis, TokenStream::new())));
            i += 2;
            continue;
        }
        match &v[i] {
            TokenTree::Group(g) => { let mut n = Group::new(g.delimiter(), rewrite(g.stream())); n.set_span(g.span()); out.push(TokenTree::Group(n)) }
            t => out.push(t.clone()),
        }
        i += 1;
    }
    out.into_iter().collect()
}

#[proc_macro_attribute]
pub fn async_fn(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() { return err("#[js::async_fn] takes no arguments") }
    let v: Vec<TokenTree> = item.into_iter().collect();
    let Some(a) = v.iter().position(|t| is_ident(t, "async")) else { return err("#[js::async_fn] goes on an `async fn`") };
    if !v.get(a + 1).is_some_and(|t| is_ident(t, "fn")) { return err("#[js::async_fn] goes on an `async fn`") }
    let head = &v[..a]; // attributes and visibility
    let name = match v.get(a + 2) { Some(TokenTree::Ident(i)) => i.clone(), _ => return err("expected a function name") };
    let mut i = a + 3;
    // generics
    let mut generics = vec![];
    if v.get(i).is_some_and(|t| is_punct(t, '<')) {
        let mut depth = 0;
        loop {
            let Some(t) = v.get(i) else { return err("unclosed generics") };
            if is_punct(t, '<') { depth += 1 }
            if is_punct(t, '>') && !matches!(&v[i - 1], TokenTree::Punct(p) if p.as_char() == '-' && p.spacing() == Spacing::Joint) { depth -= 1 }
            generics.push(t.clone()); i += 1;
            if depth == 0 { break }
        }
    }
    let Some(TokenTree::Group(params)) = v.get(i).cloned() else { return err("expected parameters") };
    i += 1;
    // return type and where clause, up to the body
    let Some(body_at) = v.iter().rposition(|t| matches!(t, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace)) else { return err("expected a body") };
    let between = &v[i..body_at];
    let w = between.iter().position(|t| is_ident(t, "where")).unwrap_or(between.len());
    let ret: TokenStream = if between.len() >= 2 && is_punct(&between[0], '-') && is_punct(&between[1], '>') { stream(&between[2..w]) } else { "()".parse().unwrap() };
    let where_ = stream(&between[w..]);
    let TokenTree::Group(body) = &v[body_at] else { unreachable!() };

    // parameters: the outer function names them __a0, __a1, ...; the inner one keeps the patterns.
    // Original tokens are reused, not reprinted, so panic locations and errors point at the user's code.
    let ps: Vec<Vec<TokenTree>> = split_commas(&params.stream().into_iter().collect::<Vec<_>>());
    let (mut outer, mut inner, mut args, mut checks) = (TokenStream::new(), TokenStream::new(), TokenStream::new(), TokenStream::new());
    for (k, p) in ps.iter().enumerate() {
        if p.iter().any(|t| is_ident(t, "self")) { return err("#[js::async_fn] does not support methods with `self` yet") }
        // the first `:` that is not part of `::`
        let colon = (0..p.len()).find(|&j| is_punct(&p[j], ':') && !matches!(&p[j], TokenTree::Punct(x) if x.spacing() == Spacing::Joint) && !(j > 0 && matches!(&p[j - 1], TokenTree::Punct(x) if x.as_char() == ':' && x.spacing() == Spacing::Joint)));
        let Some(c) = colon else { return err("expected `pattern: Type` parameters") };
        let sep = if k > 0 { ts(",") } else { TokenStream::new() };
        outer.extend([sep.clone(), ts(&format!("__a{k}:")), stream(&p[c + 1..])]);
        inner.extend([sep.clone(), stream(p)]);
        args.extend([sep, ts(&format!("__a{k}"))]);
        checks.extend(ts(&format!("::js::__static_arg(&__a{k});")));
    }
    // the inner function's generic arguments, by name (lifetimes are inferred)
    let gargs: Vec<String> = if generics.len() > 2 { split_commas(&generics[1..generics.len() - 1]).into_iter().filter(|g| !g.first().is_some_and(|t| matches!(t, TokenTree::Punct(p) if p.as_char() == '\''))).map(|g| { let g = if g.first().is_some_and(|t| is_ident(t, "const")) { &g[1..] } else { &g[..] }; g[0].to_string() }).collect() } else { vec![] };
    let turbo = if gargs.is_empty() { TokenStream::new() } else { ts(&format!("::<{}>", gargs.join(", "))) };
    let gens = stream(&generics);
    let group = |d: Delimiter, t: TokenStream| TokenStream::from(TokenTree::Group(Group::new(d, t)));
    let mut inner_body = ts("#[allow(unused_imports)] use ::js::JsAwait as _;");
    inner_body.extend(rewrite(body.stream()));
    let mut inner_body_group = Group::new(Delimiter::Brace, inner_body); inner_body_group.set_span(body.span());
    let mut block = TokenStream::new();
    block.extend([ts("#[unsafe(link_section = \"js:async\")] fn __js_async_body"), gens.clone(), group(Delimiter::Parenthesis, inner), ts("->"), ret.clone(), where_.clone(), TokenStream::from(TokenTree::Group(inner_body_group))]);
    block.extend(checks);
    let mut call = ts("__js_async_body"); call.extend([turbo, group(Delimiter::Parenthesis, args)]);
    block.extend([ts("::js::__promise"), group(Delimiter::Parenthesis, call)]);
    let mut out = stream(head);
    out.extend([ts("fn"), TokenStream::from(TokenTree::Ident(name)), gens, group(Delimiter::Parenthesis, outer), ts("-> ::js::Promise<"), ret, ts(">"), where_, group(Delimiter::Brace, block)]);
    out
}
