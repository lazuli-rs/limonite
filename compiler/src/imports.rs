//! Calls to JavaScript, and JS-specific intrinsics.
//!
//! `#[link_name = "js:..."]` on a foreign function says what to emit:
//!   `js:solid-js#createSignal`   call an imported function     `js:#console.log`    call a global
//!   `js:.addEventListener`       call a method of argument 0    `js:get.value`       read a property of argument 0
//!   `js:set.value`               write a property               `js:val#document`    read a global
//!   `js:new#Date`                construct                      `js:= $0 + {mod#f}`  an expression, with `$n` and `{module#name}`
//!   `js:const ...`               evaluate once per module       `js:once ...`        run once when the module loads
//!   `js:weak`                    call argument 0, a function, only if the program uses its module otherwise
//!   `js:split`                   a Promise of argument 0, a function, loaded from a chunk of its own (module.rs)
use crate::cg::{Cx, F, R};
use crate::js::*;
use crate::rep::Kind;
use rustc_middle::ty::{self, Instance, Ty};

/// The identifiers JS text names (not a property after `.`, not an argument `$0`, not inside a string): those a
/// template's code may mean as globals
pub fn idents(text: &str) -> Vec<String> {
    let (mut out, cs): (Vec<String>, Vec<char>) = (vec![], text.chars().collect());
    let (mut i, mut quote) = (0, None::<char>);
    while i < cs.len() {
        let c = cs[i];
        if let Some(q) = quote { if c == '\\' { i += 2; continue } if c == q { quote = None } i += 1; continue }
        if c == '"' || c == '\'' || c == '`' { quote = Some(c); i += 1; continue }
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '_' || cs[i] == '$') { i += 1 }
            let w: String = cs[start..i].iter().collect();
            let property = cs[..start].iter().rev().find(|c| !c.is_whitespace()) == Some(&'.');
            let placeholder = w.starts_with('$') && w.len() > 1 && w[1..].chars().all(|c| c.is_ascii_digit());
            if !property && !placeholder { out.push(w) }
            continue;
        }
        i += 1;
    }
    out
}
/// The identifiers a `js:` link name's JS means as globals: a template's (`= ..`, `const ..`, `once ..`) and a global
/// it names (`#console.log`, `val#document`, `new#Date`); not an imported module's names, which get local names.
/// Module-level and local names stay clear of them (module.rs `template_globals`, tree.rs), so that a Rust item or
/// variable named `alert` does not take the place of the global `alert` a template calls.
pub fn js_idents(d: &str) -> Vec<String> {
    if let Some(t) = d.strip_prefix("= ").or_else(|| d.strip_prefix("const ")).or_else(|| d.strip_prefix("once ")) {
        // (not a `{module#name}`: an import, which gets a local name of its own)
        let mut plain = String::new(); let mut rest = t;
        while let Some(i) = rest.find('{') {
            plain.push_str(&rest[..i]);
            let after = &rest[i + 1..];
            match after.find('}') { Some(j) if after[..j].contains('#') && !after[..j].contains(' ') => rest = &after[j + 1..], _ => { plain.push('{'); rest = after } }
        }
        plain.push_str(rest);
        return idents(&plain)
    }
    let Some((m, n)) = d.split_once('#') else { return vec![] };
    if !(m.is_empty() || m == "val" || m == "new") { return vec![] }
    n.split('.').next().filter(|x| !x.is_empty()).map(|x| vec![x.to_string()]).unwrap_or_default()
}

impl<'tcx> Cx<'tcx> {
    pub fn import(&self, path: &str) -> E {
        let (m, n) = path.split_once('#').unwrap_or(("", path));
        if m.is_empty() { return glob(n) }
        let key = (m.to_string(), n.to_string());
        if let Some(l) = self.imports.borrow().get(&key) { return glob(l) }
        let l = self.fresh(n);
        self.imports.borrow_mut().insert(key, l.clone());
        glob(&l)
    }
    pub fn is_text(&self, t: Ty<'tcx>) -> bool {
        match t.kind() {
            ty::Ref(_, i, _) => matches!(i.kind(), ty::Str) || self.is_text(*i),
            ty::Adt(a, _) => crate::overlay::path(self.tcx, a.did()) == "alloc::string::String",
            _ => false,
        }
    }
    fn to_js(&self, e: E, t: Ty<'tcx>) -> E {
        if self.is_text(t) { return crate::js::call("$str", vec![e]) }
        // (an Option of text: undefined for None, else the JS string)
        if matches!(self.kind(t), Kind::EnumOpt { ty, .. } if self.is_text(ty)) { return crate::js::call("$optStrToJs", vec![e]) }
        if let Some(x) = self.option_to_js(e.clone(), t) { return x }
        // a slice or Vec of numbers: a typed array over the same elements, so JS writes through `&mut [u8]` land in
        // the Rust slice; of anything else, a JS array of the elements
        let inner = t.builtin_deref(true).unwrap_or(t);
        match self.kind(t) {
            Kind::Slice(_) | Kind::RefVal(_) | Kind::Ref(_) if matches!(self.kind(inner), Kind::Slice(_)) || matches!(inner.kind(), ty::Slice(_)) => crate::js::call("$sliceToJs", vec![e]),
            Kind::Vec(_) => crate::js::call("$sliceToJs", vec![e]),
            _ => e,
        }
    }
    fn from_js(&self, e: E, t: Ty<'tcx>) -> E {
        if self.is_text(t) { return crate::js::call("$stringFrom", vec![e]) }
        match self.kind(t) {
            Kind::EnumOpt { ty, .. } if !self.is_text(ty) => bin("??", e, E::Null),
            // (an Option of text from JS, `Element::get_attribute`: None for null or undefined, else a Rust String)
            Kind::EnumOpt { .. } => crate::js::call("$optStringFrom", vec![e]),
            // a typed array (or array) from JS as a Rust vector of its elements
            Kind::Vec(_) => crate::js::call("$vecFromJs", vec![e]),
            // an Option kept as an object (`Option<JsValue>`, whose value may itself be null): null and undefined are None
            Kind::EnumClass if self.is_option(t) => {
                // (the class needs its None and Some)
                let _ = self.make_variant(t, rustc_abi::VariantIdx::from_u32(0), vec![]);
                let _ = self.make_variant(t, rustc_abi::VariantIdx::from_u32(1), vec![E::Undef]);
                crate::js::call("$optionFrom", vec![e, glob(&self.class(t))])
            }
            _ => e,
        }
    }
    /// `core::option::Option<T>`
    fn is_option(&self, t: Ty<'tcx>) -> bool { t.ty_adt_def().is_some_and(|a| crate::overlay::path(self.tcx, a.did()) == "core::option::Option") }
    /// An Option kept as an object, given to JS: its value, or undefined
    fn option_to_js(&self, e: E, t: Ty<'tcx>) -> Option<E> {
        if matches!(self.kind(t), Kind::EnumClass) && self.is_option(t) { Some(crate::js::call("$optionTo", vec![e])) } else { None }
    }
}

pub fn call<'tcx>(f: &mut F<'_, 'tcx>, d: &str, args: Vec<E>, tys: &[Ty<'tcx>], dt: Ty<'tcx>) -> R<Option<E>> {
    let cx = f.cx;
    let mut a: Vec<E> = args.into_iter().zip(tys).map(|(e, t)| { let mut x = cx.to_js(e, *t); simp_all(&mut x); x }).collect();
    let (mode, d) = match d { d if d.starts_with("const ") => (1, &d[6..]), d if d.starts_with("once ") => (2, &d[5..]), d => (0, d) };
    let take = |a: &mut Vec<E>| if a.is_empty() { Err(format!("js import {d} needs an argument")) } else { Ok(a.remove(0)) };
    let e = if d == "weak" {
        // `js:weak`: a call to a module's `install` kept only when the program reaches that module another way
        // (module.rs, `weak_installs`)
        // (a variable holding the function until the optimizer puts the function's name in its place; one it does not
        // stays a plain call)
        crate::js::call("$weak", vec![take(&mut a)?])
    } else if d == "split" {
        // `js:split`: the function, from a module of its own that the program loads when it gets here (module.rs,
        // `split_points`); what only that function reaches is left out of the module that loads first
        crate::js::call("$split", vec![take(&mut a)?])
    } else if let Some(t) = d.strip_prefix("= ") {
        let mut ps = vec![]; let mut lit = String::new();
        let mut it = t.chars().peekable();
        while let Some(c) = it.next() {
            if c == '$' && it.peek().is_some_and(|c| c.is_ascii_digit()) {
                let i = it.next().unwrap().to_digit(10).unwrap() as usize;
                ps.push(Part::Lit(std::mem::take(&mut lit))); ps.push(Part::Ex(a.get(i).cloned().ok_or("js import argument")?));
            } else if c == '{' && { let r: String = it.clone().collect(); r.split('}').next().is_some_and(|x| x.contains('#') && !x.contains(' ')) } {
                let mut n = String::new(); for c in it.by_ref() { if c == '}' { break } n.push(c) }
                ps.push(Part::Lit(std::mem::take(&mut lit))); ps.push(Part::Ex(cx.import(&n)));
            } else { lit.push(c) }
        }
        ps.push(Part::Lit(lit));
        E::Inline(ps.into_iter().filter(|p| !matches!(p, Part::Lit(l) if l.is_empty())).collect())
    } else if let Some(m) = d.strip_prefix("get.") { mem(take(&mut a)?, m) }
    else if let Some(m) = d.strip_prefix("set.") { let o = take(&mut a)?; let v = take(&mut a)?; f.cur.push(S::Assign(mem(o, m), v)); return Ok(None) }
    else if let Some(m) = d.strip_prefix('.') { let o = take(&mut a)?; mcall(o, m, a) }
    else if let Some(m) = d.strip_prefix("new") { let E::Glob(n) = cx.import(m) else { unreachable!() }; E::New(n, a) }
    else if let Some(m) = d.strip_prefix("val") { cx.import(m) }
    else { E::Call(b(cx.import(d)), a) };
    match mode {
        1 => { let key = format!("js {e:?}"); let n = cx.hoist(&key, "tmpl", e); return Ok(Some(glob(&n))) }
        2 => { if !cx.inits.borrow().contains(&e) { cx.inits.borrow_mut().push(e) } return Ok(None) }
        _ => {}
    }
    Ok(Some(if cx.void(dt) { e } else { cx.from_js(e, dt) }))
}

/// Functions marked `#[link_section = "js:..."]`.
pub fn intrinsic<'tcx>(f: &mut F<'_, 'tcx>, k: &str, inst: Instance<'tcx>, a: &[(E, Ty<'tcx>)], _dt: Ty<'tcx>) -> R<E> {
    let cx = f.cx;
    Ok(match k {
        // any Rust value as an opaque JS value, and back
        "wrap" | "unwrap" => a[0].0.clone(),
        "undefined" => E::Undef,
        // JS async: the Promise is the JS value itself; `$await` prints as `await`
        "await" => crate::js::call("$await", vec![a[0].0.clone()]),
        "promise" => if cx.void(a[0].1) { E::Var(f.promise.take().ok_or("js::__promise without the async call before it")?) } else { a[0].0.clone() },
        "settle" => crate::js::call("$settle", vec![a[0].0.clone()]),
        "text" => call_str(a[0].0.clone()),
        "string" => crate::js::call("$stringFrom", vec![a[0].0.clone()]),
        "array" => crate::js::call("$array", vec![a[0].0.clone()]),
        // a Rust closure as a JS function; the number is how many arguments JS passes
        "closure0" | "closure1" => {
            let (env, ft) = a[0].clone();
            let n = if k == "closure0" { 0 } else { 1 };
            let tr = cx.tcx.lang_items().fn_mut_trait().ok_or("FnMut")?;
            let m = cx.tcx.associated_items(tr).in_definition_order().find(|i| i.is_fn()).ok_or("call_mut")?.def_id;
            let targs: Vec<Ty<'tcx>> = inst.args.types().collect();
            let arg_tuple = Ty::new_tup(cx.tcx, if n == 0 { &[] } else { &targs[..1] });
            let i = Instance::expect_resolve(cx.tcx, cx.env, m, cx.tcx.mk_args(&[ft.into(), arg_tuple.into()]), rustc_span::DUMMY_SP);
            let ps: Vec<V> = (0..n).map(|_| f.tmp()).collect();
            let mut args = vec![];
            if !cx.void(ft) {
                // call_mut takes a pointer to the environment
                let rt = if cx.fn_closure(i) { Ty::new_imm_ref(cx.tcx, cx.tcx.lifetimes.re_erased, ft) } else { Ty::new_mut_ref(cx.tcx, cx.tcx.lifetimes.re_erased, ft) };
                let e = match cx.kind(rt) { Kind::RefVal(_) => env, _ if cx.ind(ft) => env, _ => E::New("Cell".into(), vec![env]) };
                let v = f.tmp(); f.cur.push(S::Assign(E::Var(v), e)); args.push(E::Var(v));
            }
            if n == 1 && !cx.void(targs[0]) { args.push(E::Var(ps[0])) }
            // JS may call it after a panic: `$entry` refuses then (poison)
            call_rt("$entry", E::Arrow(ps, vec![], Some(b(E::Call(b(glob(&cx.fn_name(i))), args)))))
        }
        _ => return Err(format!("unknown JS intrinsic {k}")),
    })
}
fn call_str(e: E) -> E { crate::js::call("$str", vec![e]) }
fn call_rt(f: &str, e: E) -> E { crate::js::call(f, vec![e]) }
