//! `view! { <div class="a">"text" {expr}</div> }` -> a Solid template plus the code that fills it in.
extern crate proc_macro;
use proc_macro::{Delimiter, TokenStream, TokenTree};
use std::iter::Peekable;
type It = Peekable<proc_macro::token_stream::IntoIter>;

enum Attr { Text(String, String), Dynamic(String, TokenStream) }
enum Child { El(El), Text(String), Expr(TokenStream) }
struct El { tag: String, attrs: Vec<Attr>, kids: Vec<Child> }

fn punct(it: &mut It, c: char) { match it.next() { Some(TokenTree::Punct(p)) if p.as_char() == c => {} t => panic!("view!: expected `{c}`, found {t:?}") } }
fn is(it: &mut It, c: char) -> bool { matches!(it.peek(), Some(TokenTree::Punct(p)) if p.as_char() == c) }
fn name(it: &mut It) -> String {
    let mut n = match it.next() { Some(TokenTree::Ident(i)) => i.to_string(), t => panic!("view!: expected a name, found {t:?}") };
    while is(it, '-') || is(it, ':') { if let Some(TokenTree::Punct(p)) = it.next() { n.push(p.as_char()) } n += &it.next().unwrap().to_string() }
    n
}
fn lit(t: &TokenTree) -> String {
    let s = t.to_string();
    if let Some(x) = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) { x.replace("\\\"", "\"").replace("\\n", "\n").replace("\\\\", "\\") } else { s }
}
fn el(it: &mut It) -> El {
    punct(it, '<');
    let tag = name(it);
    let mut attrs = vec![];
    loop {
        if is(it, '/') { it.next(); punct(it, '>'); return El { tag, attrs, kids: vec![] } }
        if is(it, '>') { it.next(); break }
        let n = name(it);
        if !is(it, '=') { attrs.push(Attr::Text(n, String::new())); continue }
        punct(it, '=');
        match it.next() {
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace => attrs.push(Attr::Dynamic(n, g.stream())),
            Some(t @ TokenTree::Literal(_)) => attrs.push(Attr::Text(n, lit(&t))),
            t => panic!("view!: expected a value for {n}, found {t:?}"),
        }
    }
    let mut kids = vec![];
    loop {
        if is(it, '<') {
            let mut ahead = it.clone(); ahead.next();
            if matches!(ahead.peek(), Some(TokenTree::Punct(p)) if p.as_char() == '/') { it.next(); it.next(); let c = name(it); assert!(c == tag, "view!: <{tag}> closed by </{c}>"); punct(it, '>'); return El { tag, attrs, kids } }
            kids.push(Child::El(el(it)));
            continue;
        }
        match it.next() {
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace => kids.push(Child::Expr(g.stream())),
            Some(t @ TokenTree::Literal(_)) => kids.push(Child::Text(lit(&t))),
            t => panic!("view!: unexpected {t:?} inside <{tag}>"),
        }
    }
}
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;") }
const VOID: &[&str] = &["input", "br", "hr", "img", "link", "meta"];
const DELEGATED: &[&str] = &["beforeinput", "click", "dblclick", "contextmenu", "focusin", "focusout", "input", "keydown", "keyup", "mousedown", "mousemove", "mouseout", "mouseover", "mouseup", "pointerdown", "pointermove", "pointerout", "pointerover", "pointerup", "touchend", "touchmove", "touchstart"];

struct Gen { html: String, walk: String, late: String, n: usize, events: Vec<String> }
impl Gen {
    fn el(&mut self, e: &El, var: &str) {
        self.html += &format!("<{}", e.tag);
        for a in &e.attrs {
            match a {
                Attr::Text(n, v) => self.html += &if v.is_empty() { format!(" {n}") } else if v.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) { format!(" {n}={v}") } else { format!(" {n}=\"{}\"", esc(v)) },
                Attr::Dynamic(n, x) => {
                    if let Some(ev) = n.strip_prefix("on:") {
                        if DELEGATED.contains(&ev) {
                            if !self.events.contains(&ev.to_string()) { self.events.push(ev.into()) }
                            self.late += &format!("{{ unsafe extern \"C\" {{ #[link_name = \"js:set._$${ev}\"] safe fn __on(e: ::solid::JsValue, f: ::solid::JsValue); }} __on({var}, ::solid::closure1::<::solid::Event, _, _>({x})); }}");
                        } else {
                            self.late += &format!("{{ unsafe extern \"C\" {{ #[link_name = \"js:= $0.addEventListener('{ev}', $1)\"] safe fn __on(e: ::solid::JsValue, f: ::solid::JsValue); }} __on({var}, ::solid::closure1::<::solid::Event, _, _>({x})); }}");
                        }
                    } else {
                        let d = match n.strip_prefix("prop:") { Some(p) => format!("js:set.{p}"), None => format!("js:= $0.setAttribute('{n}', $1)") };
                        self.late += &format!("{{ unsafe extern \"C\" {{ #[link_name = \"{d}\"] safe fn __set(e: ::solid::JsValue, v: ::solid::JsValue); }} let __e = {var}; ::solid::dom::effect(::solid::Child::into_js({x}), ::solid::closure1(move |v: ::solid::JsValue| __set(__e, v))); }}");
                    }
                }
            }
        }
        self.html.push('>');
        if VOID.contains(&e.tag.as_str()) { return }
        // text and elements are in the template; expressions are inserted later
        let mut prev: Option<String> = None;
        for (i, k) in e.kids.iter().enumerate() {
            let only = e.kids.len() == 1;
            let next_is_static_el = matches!(e.kids.get(i + 1), Some(Child::El(_)));
            let last = i + 1 == e.kids.len();
            let mut node = |g: &mut Gen, prev: &mut Option<String>, need: bool| -> String {
                let v = format!("__el{}", g.n); g.n += 1;
                let src = match prev { None => format!("::solid::dom::first_child({var})"), Some(p) => format!("::solid::dom::next_sibling({p})") };
                g.walk += &format!("let {v} = {src};");
                let _ = need;
                *prev = Some(v.clone());
                v
            };
            match k {
                Child::Text(t) => { self.html += &esc(t); if e.kids[i + 1..].iter().any(|k| matches!(k, Child::El(_)) ) || e.kids[i + 1..].iter().enumerate().any(|(j, k)| matches!(k, Child::Expr(_)) && i + 1 + j + 1 < e.kids.len()) { node(self, &mut prev, true); } }
                Child::El(c) => {
                    let needed = has_dynamic(c) || (i > 0 && matches!(e.kids[i - 1], Child::Expr(_))) || e.kids[i + 1..].iter().any(|k| match k { Child::El(c) => has_dynamic(c), Child::Expr(_) => false, _ => false }) || e.kids[i + 1..].windows(2).any(|w| matches!(w, [Child::Expr(_), _]));
                    let v = if needed { node(self, &mut prev, true) } else { String::new() };
                    self.el(c, &v);
                }
                Child::Expr(x) => {
                    let c = format!("::solid::Child::into_js({{ {x} }})");
                    if only { self.late += &format!("::solid::dom::insert({var}, {c});") }
                    else if last { self.late += &format!("::solid::dom::insert_last({var}, {c});") }
                    else if next_is_static_el { // marker is the next element, named when it is reached
                        self.late += &format!("::solid::dom::insert_before({var}, {c}, __el{});", self.n);
                    } else {
                        self.html += "<!>";
                        let v = node(self, &mut prev, true);
                        self.late += &format!("::solid::dom::insert_before({var}, {c}, {v});");
                    }
                }
            }
        }
        self.html += &format!("</{}>", e.tag);
    }
}
fn has_dynamic(e: &El) -> bool { e.attrs.iter().any(|a| matches!(a, Attr::Dynamic(..))) || e.kids.iter().any(|k| match k { Child::El(c) => has_dynamic(c), Child::Expr(_) => true, _ => false }) }

#[proc_macro]
pub fn view(ts: TokenStream) -> TokenStream {
    let mut it = ts.into_iter().peekable();
    let e = el(&mut it);
    let mut g = Gen { html: String::new(), walk: String::new(), late: String::new(), n: 1, events: vec![] };
    g.el(&e, "__el0");
    let ev: String = if g.events.is_empty() { String::new() } else { format!("{{ unsafe extern \"C\" {{ #[link_name = \"js:once = {{@solidjs/web#delegateEvents}}([{}])\"] safe fn __delegate(); }} __delegate(); }}", g.events.iter().map(|e| format!("'{e}'")).collect::<Vec<_>>().join(",")) };
    format!("{{ unsafe extern \"C\" {{ #[link_name = \"js:const @solidjs/web#template\"] safe fn __template(html: &str) -> ::solid::JsValue; }}
        {ev} let __el0 = ::solid::dom::instantiate(__template({:?})); {} {} ::solid::Node(__el0) }}", g.html, g.walk, g.late).parse().unwrap()
}
