//! Compiles everything reachable from `main` and writes one ES module.
use crate::cg::*;
use crate::js::*;
use crate::rep::Kind;
use crate::tree;
use rustc_abi::{FIRST_VARIANT, VariantIdx};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Instance, Ty, TyCtxt};
use std::collections::{BTreeSet, HashMap, HashSet};

impl<'tcx> Cx<'tcx> {
    pub fn byte_data(&self, g: &str) -> Option<Vec<u8>> {
        for (n, e) in self.defs.borrow().iter() {
            if n == g {
                return match e {
                    E::Call(f, a) if matches!(&**f, E::Mem(o, m) if m == "of" && **o == glob("Uint8Array")) => a.iter().map(|x| if let E::Num(n) = x { Some(*n as u8) } else { None }).collect(),
                    E::Call(f, a) => match (&**f, a.as_slice()) { (E::Mem(o, m), [E::Num(v)]) if m == "fill" => match &**o { E::New(_, k) => match k[0] { E::Num(n) => Some(vec![*v as u8; n as usize]), _ => None }, _ => None }, _ => None },
                    _ => None,
                };
            }
        }
        None
    }
    pub fn need_formatter(&self, i: Instance<'tcx>) {
        let sig = self.tcx.instantiate_bound_regions_with_erased(self.tcx.fn_sig(i.def_id()).instantiate_identity().skip_norm_wip());
        if let Some(t) = sig.inputs().get(1).and_then(|t| t.builtin_deref(true)) {
            if self.fmt.borrow().is_none() { *self.fmt.borrow_mut() = Some(self.tcx.normalize_erasing_regions(self.env, ty::Unnormalized::new_wip(self.tcx.erase_and_anonymize_regions(t)))); }
        }
    }
}

thread_local! {
    /// per class: its fields that every `new` gives the same literal, set in the constructor (`fixed_ctor_args`)
    static FIXED: std::cell::RefCell<HashMap<String, Vec<(String, E)>>> = Default::default();
    /// per class given a `$copy` (`clone_calls`): its fields, and whether each is `.slice()`d
    static COPY: std::cell::RefCell<HashMap<String, Vec<(String, bool)>>> = Default::default();
}

/// Finds the classes whose constructor gets the same literal for a field at every `new` in the program, and takes
/// those arguments out (`FIXED` puts them in the constructor). Only plain struct classes that no other code makes:
/// no `$clone`, `$set`, `$blank`, byte offsets, raw memory or split 64-bit fields; not made in a text function, a
/// constant or the module's start-up code; nor the formatter's and `Location`'s (made by the runtime's helpers).
fn fixed_ctor_args<'tcx>(cx: &Cx<'tcx>, funs: &mut Vec<(String, Out)>) {
    FIXED.with(|x| x.borrow_mut().clear());
    COPY.with(|x| x.borrow_mut().clear());
    let split = cx.split64.borrow().clone();
    let mut no: HashSet<String> = HashSet::new();
    let fmt = *cx.fmt.borrow();
    if let Some(t) = fmt { no.insert(cx.class(t)); if let Some(o) = cx.fields(t, FIRST_VARIANT).iter().find(|f| f.0 == "options") { no.insert(cx.class(o.1)); } }
    if let Some(t) = *cx.loc_ty.borrow() { no.insert(cx.class(t)); }
    let mut fields: HashMap<String, Vec<String>> = HashMap::new();
    for (t, c) in cx.classes.borrow().iter() {
        if cx.kind(*t) != Kind::Struct || matches!(t.kind(), ty::Coroutine(..)) || c.clone || c.set || c.raw || c.blank || c.offs { continue }
        let fs: Vec<String> = cx.fields(*t, FIRST_VARIANT).into_iter().filter(|f| !cx.void(f.1)).map(|f| f.0).collect();
        if fs.is_empty() || fs.iter().any(|f| split.contains_key(f)) { continue }
        fields.insert(c.name.clone(), fs);
    }
    let mut made = |e: &E, no: &mut HashSet<String>| e.walk(&mut |x| if let E::New(c, _) = x { no.insert(c.clone()); });
    for (_, e) in cx.defs.borrow().iter() { made(e, &mut no) }
    for e in cx.inits.borrow().iter() { made(e, &mut no) }
    for (_, e, _) in cx.thread_locals.borrow().iter() { made(e, &mut no) }
    for (_, o) in funs.iter() { if let Out::Text(t) = o { for c in fields.keys() { if t.contains(&format!("new {c}(")) { no.insert(c.clone()); } } } }
    // the literal each field gets everywhere (`None`: not one literal)
    let mut lit: HashMap<String, Vec<Option<E>>> = HashMap::new();
    let mut see = |c: &str, a: &[E], lit: &mut HashMap<String, Vec<Option<E>>>, no: &mut HashSet<String>| {
        let Some(fs) = fields.get(c) else { return };
        if a.len() != fs.len() { no.insert(c.to_string()); return }
        let l = lit.entry(c.to_string()).or_insert_with(|| a.iter().map(|x| x.is_lit().then(|| x.clone())).collect());
        for (i, x) in a.iter().enumerate() { if l[i].as_ref().is_some_and(|y| y != x) { l[i] = None } }
    };
    for (_, o) in funs.iter() {
        let Out::Fun(f) = o else { continue };
        let mut g = |e: &E| e.walk(&mut |x| if let E::New(c, a) = x { see(c, a, &mut lit, &mut no) });
        for bl in &f.blocks { for s in &bl.s { match s { S::Assign(l, e) => { g(l); g(e) } S::Expr(e) => g(e), S::Check(a, m) => { g(a); g(m) } S::Let(_, Some(e), _) => g(e), _ => {} } } if let Some(e) = bl.t.expr() { g(e) } }
    }
    let mut fixed: HashMap<String, Vec<(String, E)>> = HashMap::new();
    let mut drop: HashMap<String, Vec<bool>> = HashMap::new();
    for (c, l) in &lit {
        if no.contains(c) { continue }
        let fs = &fields[c];
        let d: Vec<bool> = l.iter().map(|x| x.is_some()).collect();
        if !d.iter().any(|x| *x) { continue }
        fixed.insert(c.clone(), fs.iter().zip(l).filter_map(|(f, x)| x.clone().map(|x| (f.clone(), x))).collect());
        drop.insert(c.clone(), d);
    }
    if drop.is_empty() { return }
    for (_, o) in funs.iter_mut() {
        let Out::Fun(f) = o else { continue };
        let mut g = |e: &mut E| e.walk_mut(&mut |x| if let E::New(c, a) = x { if let Some(d) = drop.get(c) { let mut i = 0; a.retain(|_| { i += 1; !d[i - 1] }) } });
        for bl in f.blocks.iter_mut() {
            for s in bl.s.iter_mut() { match s { S::Assign(l, e) => { g(l); g(e) } S::Expr(e) => g(e), S::Check(a, m) => { g(a); g(m) } S::Let(_, Some(e), _) => g(e), _ => {} } }
            if let Some(e) = bl.t.expr_mut() { g(e) }
        }
    }
    FIXED.with(|x| *x.borrow_mut() = fixed);
}

/// `new C(x.a, x.b.slice(), x.c)`, a copy of `x` field by field that stayed a copy: `C.$copy(x)`, a static
/// method of C doing the same (`x` need not be a C: a struct of another type with the same fields is copied too). For
/// plain struct classes whose fields are numbers, references or arrays of them (an array field `.slice()`d).
/// String literals left in functions (`$s("placement")`: a property name, a key, a message) become module constants
/// made once, so a call no longer looks the text up in the runtime's table each time. `$s` hands out one `Text` per
/// literal already, so the value is the same object as before. (Late: the optimizer's rewrites read `$s("..")` calls.)
fn hoist_strs<'tcx>(cx: &Cx<'tcx>, funs: &mut Vec<(String, Out)>) {
    let mut made: Vec<(String, E)> = vec![];
    let mut name_of = |s: &String| -> String {
        let key = format!("str {s}");
        if let Some(n) = cx.hoisted.borrow().get(&key) { return n.clone() }
        let n = cx.fresh(&format!("S{}", made.len()));
        cx.hoisted.borrow_mut().insert(key, n.clone());
        made.push((n.clone(), call("$s", vec![E::Str(s.clone())])));
        n
    };
    for (_, o) in funs.iter_mut() {
        let Out::Fun(f) = o else { continue };
        let mut g = |e: &mut E| e.walk_mut(&mut |x| {
            let E::Call(h, a) = x else { return };
            if **h != glob("$s") || a.len() != 1 { return }
            let E::Str(s) = &a[0] else { return };
            *x = glob(&name_of(s));
        });
        for bl in f.blocks.iter_mut() {
            for s in bl.s.iter_mut() { match s { S::Assign(l, e) => { for k in l.kids_mut() { g(k) } g(e) } S::Expr(e) => g(e), S::Check(a, m) => { g(a); g(m) } S::Let(_, Some(e), _) => g(e), _ => {} } }
            if let Some(e) = bl.t.expr_mut() { g(e) }
        }
    }
    // (first among the constants: nothing defined before them may need one at load)
    cx.defs.borrow_mut().splice(0..0, made);
}

fn clone_calls<'tcx>(cx: &Cx<'tcx>, funs: &mut Vec<(String, Out)>) {
    COPY.with(|x| x.borrow_mut().clear());
    let split = cx.split64.borrow().clone();
    let fixed: HashSet<String> = FIXED.with(|x| x.borrow().keys().cloned().collect());
    // per class: each field and whether it is `.slice()`d
    let mut shape: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    'c: for (t, c) in cx.classes.borrow().iter() {
        if cx.kind(*t) != Kind::Struct || matches!(t.kind(), ty::Coroutine(..)) || fixed.contains(&c.name) { continue }
        let mut fs = vec![];
        for (n, ft) in cx.fields(*t, FIRST_VARIANT) {
            if cx.void(ft) { continue }
            if split.contains_key(&n) { continue 'c }
            let mut k = cx.kind(ft);
            while let Kind::New(_, i) = k { k = cx.kind(i) }
            // (a shared TypeId field is copied as the same array: cg.rs `clone_e`)
            let slice = match k { _ if cx.share_type_ids && cx.is_type_id(ft) => false, Kind::Arr(el, _) if !cx.needs_clone(el) => true, k if k.indirect() => continue 'c, _ => false };
            fs.push((n, slice));
        }
        // (one field: the copy is no longer than the call)
        if fs.len() < 2 { continue }
        shape.insert(c.name.clone(), fs);
    }
    fn read(e: &E) -> bool { match e { E::Mem(o, _) => read(o), E::Var(_) | E::Glob(_) => true, _ => false } }
    let mut used: HashSet<String> = HashSet::new();
    for (_, o) in funs.iter_mut() {
        let Out::Fun(f) = o else { continue };
        let mut g = |e: &mut E| e.walk_mut(&mut |x| {
            let E::New(c, a) = x else { return };
            let Some(fs) = shape.get(c) else { return };
            if a.len() != fs.len() { return }
            let base = match &a[0] { E::Mem(o, _) => (**o).clone(), E::Call(m, _) => match &**m { E::Mem(o, _) => match &**o { E::Mem(o, _) => (**o).clone(), _ => return }, _ => return }, _ => return };
            if !read(&base) { return }
            let same = fs.iter().zip(a.iter()).all(|((n, sl), e)| *e == if *sl { mcall(mem(base.clone(), n), "slice", vec![]) } else { mem(base.clone(), n) });
            if same { used.insert(c.clone()); *x = mcall(glob(c), "$copy", vec![base]) }
        });
        for bl in f.blocks.iter_mut() {
            for s in bl.s.iter_mut() { match s { S::Assign(l, e) => { for k in l.kids_mut() { g(k) } g(e) } S::Expr(e) => g(e), S::Check(a, m) => { g(a); g(m) } S::Let(_, Some(e), _) => g(e), _ => {} } }
            if let Some(e) = bl.t.expr_mut() { g(e) }
        }
    }
    COPY.with(|x| *x.borrow_mut() = shape.into_iter().filter(|(c, _)| used.contains(c)).collect());
}

fn class_text<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>, c: &Class) -> String {
    let mut o = String::new();
    let ext = if c.raw { " extends Obj" } else { "" };
    let sup = if c.raw { "super(); " } else { "" };
    match cx.kind(t) {
        Kind::Struct => {
            let fs: Vec<(String, Ty<'tcx>)> = cx.fields(t, FIRST_VARIANT).into_iter().filter(|f| !cx.void(f.1)).collect();
            let ps: Vec<&str> = fs.iter().map(|f| f.0.as_str()).collect();
            let arg = |n: &str| if tree::is_reserved(n) { format!("{n}_") } else { n.to_string() };
            // (fields every `new` gives the same literal: `fixed_ctor_args`)
            let fixed: HashMap<String, String> = FIXED.with(|x| x.borrow().get(&c.name).map(|v| v.iter().map(|(f, e)| (f.clone(), print_e(e))).collect()).unwrap_or_default());
            let arg = |n: &str| fixed.get(n).cloned().unwrap_or_else(|| arg(n));
            o += &format!("class {}{ext} {{\n  constructor({}) {{\n", c.name, ps.iter().filter(|p| !fixed.contains_key(**p)).map(|p| arg(p)).collect::<Vec<_>>().join(", "));
            if c.raw { o += "    super();\n" }
            // u64/i64 fields kept as two halves (fields64.rs): the constructor still takes the BigInt
            let split = cx.split64.borrow().clone();
            for p in &ps {
                match split.get(*p) {
                    // (a blank of uninitialized memory passes undefined)
                    Some(&signed) => o += &format!("    {}[0] = {} ?? 0n;\n    this.{p}$lo = $I2[0];\n    this.{p}$hi = $I2[1];\n", if signed { "$S2" } else { "$B2" }, arg(p)),
                    None => o += &format!("    this.{p} = {};\n", arg(p)),
                }
            }
            o += "  }\n";
            let cp = |f: &(String, Ty<'tcx>), src: &str| print_e(&cx.clone_e(f.1, mem(glob(src), &f.0)));
            let any_split = ps.iter().any(|p| split.contains_key(*p));
            if c.clone && !any_split { o += &format!("  $clone() {{\n    return new {}({});\n  }}\n", c.name, fs.iter().map(|f| cp(f, "this")).collect::<Vec<_>>().join(", ")) }
            if c.clone && any_split {
                // the halves are copied as they are; the fields in the constructor's order, so the object has its shape
                o += &format!("  $clone() {{\n    const o = Object.create({}.prototype);\n", c.name);
                for f in &fs { if split.contains_key(&f.0) { o += &format!("    o.{0}$lo = this.{0}$lo;\n    o.{0}$hi = this.{0}$hi;\n", f.0) } else { o += &format!("    o.{} = {};\n", f.0, cp(f, "this")) } }
                o += "    return o;\n  }\n";
            }
            if let Some(fs) = COPY.with(|x| x.borrow().get(&c.name).cloned()) {
                o += &format!("  static $copy(o) {{\n    return new {}({});\n  }}\n", c.name, fs.iter().map(|(n, sl)| if *sl { format!("o.{n}.slice()") } else { format!("o.{n}") }).collect::<Vec<_>>().join(", "));
            }
            // (an array field is overwritten in place, as its memory is natively: a pointer into it sees the new elements;
            // a blank of uninitialized memory has none yet)
            // (so is a struct field, through its own `$set` (cg.rs `flag_set`); not a TypeId, one array shared by every
            // copy, `share_type_ids`)
            let field_kind = |p: &str| fs.iter().find(|f| f.0 == p).filter(|f| !cx.is_type_id(f.1)).map(|f| cx.kind(cx.peel(f.1)));
            if c.set { o += "  $set(o) {\n"; for p in &ps { if split.contains_key(*p) { o += &format!("    this.{p}$lo = o.{p}$lo;\n    this.{p}$hi = o.{p}$hi;\n") } else { match field_kind(p) {
                Some(Kind::Arr(..)) => o += &format!("    if (this.{p} === undefined || this.{p} === o.{p}) this.{p} = o.{p}; else $setArr(this.{p}, o.{p});\n"),
                Some(Kind::Struct) => o += &format!("    if (this.{p} === undefined || this.{p} === o.{p}) this.{p} = o.{p}; else this.{p}.$set(o.{p});\n"),
                _ => o += &format!("    this.{p} = o.{p};\n"),
            } } } o += "  }\n" }
            // used through raw pointers: the number at offset 0, for a pointer cast to that number's type
            if c.raw {
                let all = cx.fields(t, FIRST_VARIANT);
                let lay = cx.layout(t);
                let first = (0..lay.fields.count()).find(|&i| lay.fields.offset(i).bytes() == 0 && i < all.len() && cx.layout(all[i].1).size.bytes() > 0);
                if let Some(i) = first { let ft = cx.peel(all[i].1); if matches!(cx.kind(ft), Kind::Num(..) | Kind::Big(64, _)) { o += &format!("  static $first = [\"{}\", \"{}\"];\n", all[i].0, cx.storage(ft)) } }
            }
            if c.blank { o += &format!("  static $blank() {{\n    return {};\n  }}\n", print_e(&cx.blank_filled(t))) }
            if c.offs {
                let lay = cx.layout(t);
                let all = cx.fields(t, FIRST_VARIANT);
                let at: Vec<String> = (0..lay.fields.count().min(all.len())).filter(|&i| !cx.void(all[i].1)).map(|i| format!("{}: \"{}\"", lay.fields.offset(i).bytes(), all[i].0)).collect();
                o += &format!("  static $offs = {{ {} }};\n", at.join(", "));
            }
            o += "}\n";
        }
        // a coroutine: the values it was made from, the state (0: not started) and every local saved in any state
        Kind::EnumClass if matches!(t.kind(), ty::Coroutine(..)) => {
            let arg = |n: &str| if tree::is_reserved(n) { format!("{n}_") } else { n.to_string() };
            let ups: Vec<(String, Ty<'tcx>)> = cx.coro_upvars(t).into_iter().filter(|u| !cx.void(u.1)).collect();
            let ty::Coroutine(d, args) = t.kind() else { unreachable!() };
            let states = cx.tcx.coroutine_layout(*d, *args).map(|l| l.variant_fields.len()).unwrap_or(0);
            let mut saved: Vec<(String, Ty<'tcx>)> = vec![];
            for v in 0..states { for f in cx.fields(t, VariantIdx::from_usize(v)) { if !cx.void(f.1) && !saved.iter().any(|s| s.0 == f.0) { saved.push(f) } } }
            o += &format!("class {}{ext} {{\n  constructor({}) {{\n    {sup}this.$tag = 0;\n", c.name, ups.iter().map(|u| arg(&u.0)).collect::<Vec<_>>().join(", "));
            for u in &ups { o += &format!("    this.{} = {};\n", u.0, arg(&u.0)) }
            for s in &saved { o += &format!("    this.{} = undefined;\n", s.0) }
            o += "  }\n";
            let all: Vec<&(String, Ty<'tcx>)> = ups.iter().chain(saved.iter()).collect();
            if c.clone {
                o += &format!("  $clone() {{\n    const o = new {}({});\n    o.$tag = this.$tag;\n", c.name, ups.iter().map(|u| print_e(&cx.clone_e(u.1, mem(glob("this"), &u.0)))).collect::<Vec<_>>().join(", "));
                for s in &saved { o += &format!("    o.{} = this.{} === undefined ? undefined : {};\n", s.0, s.0, print_e(&cx.clone_e(s.1, mem(glob("this"), &s.0)))) }
                o += "    return o;\n  }\n";
            }
            if c.set { o += "  $set(o) {\n    this.$tag = o.$tag;\n"; for s in &all { o += &format!("    this.{} = o.{};\n", s.0, s.0) } o += "  }\n" }
            o += "}\n";
        }
        _ => {
            let ty::Adt(a, _) = t.kind() else { return o };
            let mut slots: Vec<String> = vec![];
            for v in a.variants().indices() { for (n, ft) in cx.fields(t, v) { if !cx.void(ft) && !slots.contains(&n) { slots.push(n) } } }
            let arg = |n: &str| if tree::is_reserved(n) { format!("{n}_") } else { n.to_string() };
            o += &format!("class {}{ext} {{\n  constructor($tag, {}) {{\n    {sup}this.$tag = $tag;\n", c.name, slots.iter().map(|s| arg(s)).collect::<Vec<_>>().join(", "));
            for s in &slots { o += &format!("    this.{s} = {};\n", arg(s)) }
            o += "  }\n";
            for v in a.variants().indices() {
                if !c.variants.contains(&v) { continue }
                let fs: Vec<String> = cx.fields(t, v).into_iter().filter(|f| !cx.void(f.1)).map(|f| f.0).collect();
                let last = slots.iter().rposition(|s| fs.contains(s)).map(|i| i + 1).unwrap_or(0);
                let d = print_e(&cx.discr(t, v));
                let args: Vec<String> = std::iter::once(d).chain(slots[..last].iter().map(|s| if fs.contains(s) { arg(s) } else { "undefined".into() })).collect();
                o += &format!("  static {}({}) {{\n    return new {}({});\n  }}\n", a.variant(v).name, fs.iter().map(|s| arg(s)).collect::<Vec<_>>().join(", "), c.name, args.join(", "));
            }
            if c.clone {
                let deep: Vec<String> = slots.iter().map(|s| {
                    let kinds: Vec<Ty<'tcx>> = a.variants().indices().flat_map(|v| cx.fields(t, v)).filter(|f| f.0 == *s && !cx.void(f.1)).map(|f| f.1).collect();
                    if kinds.iter().any(|k| cx.needs_clone(*k)) {
                        // the slot may hold different types in different variants
                        let mut e = format!("this.{s}");
                        for v in a.variants().indices() { for f in cx.fields(t, v) { if f.0 == *s && cx.needs_clone(f.1) { e = format!("this.$tag === {} ? {} : {e}", print_e(&cx.discr(t, v)), print_e(&cx.clone_e(f.1, mem(glob("this"), s)))) } } }
                        e
                    } else { format!("this.{s}") }
                }).collect();
                o += &format!("  $clone() {{\n    return new {}(this.$tag, {});\n  }}\n", c.name, deep.join(", "));
            }
            if c.set { o += "  $set(o) {\n    this.$tag = o.$tag;\n"; for s in &slots { o += &format!("    this.{s} = o.{s};\n") } o += "  }\n" }
            o += "}\n";
        }
    }
    o
}
fn print_e(e: &E) -> String { tree::Pr { names: &|v| format!("v{v}"), cell: &|_| false }.e(e) }

/// The identifiers of JS text outside its strings (as `idents` reads it), with the code characters around each one:
/// (start, end, the character before it, the one after it), whitespace skipped.
fn ident_spans(s: &str) -> Vec<(usize, usize, char, char)> {
    let b: Vec<(usize, char)> = s.char_indices().collect();
    let mut out = vec![];
    let (mut quote, mut esc): (Option<char>, bool) = (None, false);
    let mut depth: Vec<usize> = vec![];
    let mut braces = 0usize;
    let mut start: Option<usize> = None;
    // (a spread, `...name`, is not a property: its `.` is reported as `*`)
    let prev_code = |i: usize| {
        let mut it = b[..i].iter().rev().map(|x| x.1).skip_while(|c| c.is_whitespace());
        match (it.next(), it.next(), it.next()) { (Some('.'), Some('.'), Some('.')) => '*', (Some(c), ..) => c, _ => ' ' }
    };
    let next_code = |i: usize| b[i..].iter().map(|x| x.1).find(|c| !c.is_whitespace()).unwrap_or(' ');
    let mut i = 0;
    while i < b.len() {
        let c = b[i].1;
        if let Some(q) = quote {
            if esc { esc = false } else if c == '\\' { esc = true } else if c == q { quote = None }
            else if q == '`' && c == '{' && i > 0 && b[i - 1].1 == '$' { quote = None; depth.push(braces); braces += 1 }
            i += 1;
            continue;
        }
        let word = c.is_alphanumeric() || c == '_' || c == '$';
        if word { if start.is_none() { start = Some(i) } i += 1; continue }
        if let Some(st) = start.take() { if !b[st].1.is_ascii_digit() { out.push((b[st].0, b[i].0, prev_code(st), next_code(i))) } }
        // (as `idents`: a `'` may be an apostrophe in a comment, so it starts no string)
        match c { '"' | '`' => quote = Some(c), '{' => braces += 1, '}' => { braces = braces.saturating_sub(1); if depth.last() == Some(&braces) { depth.pop(); quote = Some('`') } } _ => {} }
        i += 1;
    }
    if let Some(st) = start { if !b[st].1.is_ascii_digit() { out.push((b[st].0, s.len(), prev_code(st), ' ')) } }
    out
}

/// Functions and classes that are the same text but for their own name: references to all but one go to that one,
/// and the others are left for the reachability pass to drop. Only generated names (`name$2`) are merged, both
/// ways: no local variable is named like them. A name written where it may also be an object's key (`{ f$2 }`) is
/// not merged.
fn merge_same(fns: &mut Vec<(String, String)>, classes: &mut Vec<(String, String)>, defs: &mut Vec<(String, String)>, extra: &mut Vec<(String, String)>, fixed: &HashSet<String>) -> HashMap<String, String> {
    let generated = |n: &str| n.contains('$') && !n.starts_with('$');
    let mut all: HashMap<String, String> = HashMap::new();
    let rename = rename_merged;
    for _ in 0..8 {
        // names that may be an object's key as well as a value (`{ f$2 }`, `{ a, f$2, b }`)
        let mut unsure: HashSet<String> = HashSet::new();
        for (_, t) in fns.iter().chain(classes.iter()).chain(defs.iter()).chain(extra.iter()) {
            for (a, z, p, q) in ident_spans(t) { if matches!(p, '{' | ',') && matches!(q, ',' | '}') { unsure.insert(t[a..z].to_string()); } }
        }
        let mut map: HashMap<String, String> = HashMap::new();
        for list in [&*fns, &*classes] {
            let mut first: HashMap<String, String> = HashMap::new();
            for (n, t) in list.iter() {
                if !generated(n) || fixed.contains(n) || unsure.contains(n) { continue }
                let own: HashMap<String, String> = [(n.clone(), "@".to_string())].into();
                let key = rename(t, &own);
                match first.get(&key) { Some(c) => { map.insert(n.clone(), c.clone()); } None => { first.insert(key, n.clone()); } }
            }
        }
        if map.is_empty() { break }
        for list in [&mut *fns, &mut *classes] { list.retain(|(n, _)| !map.contains_key(n)) }
        for (_, t) in fns.iter_mut().chain(classes.iter_mut()).chain(defs.iter_mut()).chain(extra.iter_mut()) { *t = rename(t, &map) }
        for v in all.values_mut() { if let Some(c) = map.get(v) { *v = c.clone() } }
        all.extend(map);
    }
    all
}
/// The names JS text may refer to: its identifiers outside strings, but not a property (`x.name`), an object's key
/// (`{ name: v }`), or a class's own field (`this.name`, and the constructor's parameter of that name).
fn refs(t: &str) -> HashSet<String> {
    let spans = ident_spans(t);
    let fields: HashSet<&str> = if t.starts_with("class ") { spans.iter().filter(|(a, z, p, _)| *p == '.' && t[..*a].ends_with("this.") && *z > *a).map(|(a, z, ..)| &t[*a..*z]).collect() } else { HashSet::new() };
    spans.iter().filter(|(a, z, p, q)| *p != '.' && !(*q == ':' && matches!(p, '{' | ',')) && !fields.contains(&t[*a..*z])).map(|(a, z, ..)| t[*a..*z].to_string()).collect()
}
/// The functions a text calls with `$weak(f)` (imports.rs `js:weak`), and the text without them.
fn weak_calls(t: &str, fns: &HashSet<String>) -> (Vec<String>, String) { marker_calls(t, "$weak(", fns) }
/// Where `marker` (`$split(`) is in `t` from `from` on, as a call of its own: not the end of a longer name
/// (`Handle$split(` is a function's name)
fn find_call(t: &str, marker: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(i) = t[at..].find(marker).map(|i| i + at) {
        if !t[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$') { return Some(i) }
        at = i + marker.len();
    }
    None
}
/// The functions a text names in `<marker>f)` (`$weak(`, `$split(`), and the text without those names
fn marker_calls(t: &str, marker: &str, fns: &HashSet<String>) -> (Vec<String>, String) {
    if find_call(t, marker, 0).is_none() { return (vec![], t.to_string()) }
    let mut ts = vec![]; let mut rest = String::new(); let mut at = 0;
    while let Some(i) = find_call(t, marker, at) {
        let a = i + marker.len();
        let z = t[a..].find(')').map(|z| z + a).unwrap_or(t.len());
        // (only a function's name: anything else is a reference as usual, and a plain call below)
        if fns.contains(&t[a..z]) { rest += &t[at..a]; ts.push(t[a..z].to_string()); at = z } else { rest += &t[at..z]; at = z }
    }
    rest += &t[at..];
    (ts, rest)
}
/// `/*@@alias name*/expr/*@@end*/;` (cg.rs, source maps) as `const name = expr;`, or nothing when `name` is taken: one
/// of the function's own variables (`locals`), a top-level name, or an alias already made
fn debug_aliases(t: &str, locals: Option<&HashSet<String>>, top: &HashSet<String>) -> String {
    if !t.contains("/*@@alias ") { return t.to_string() }
    let mut out = String::new();
    let mut at = 0;
    let mut made: HashSet<String> = HashSet::new();
    while let Some(i) = t[at..].find("/*@@alias ").map(|i| i + at) {
        let Some(ne) = t[i..].find("*/").map(|x| x + i) else { break };
        let name = t[i + "/*@@alias ".len()..ne].to_string();
        let Some(ee) = t[ne..].find("/*@@end*/").map(|x| x + ne) else { break };
        let expr = &t[ne + 2..ee];
        let mut stop = ee + "/*@@end*/".len();
        if t[stop..].starts_with(';') { stop += 1 }
        out += &t[at..i];
        let taken = locals.is_some_and(|l| l.contains(&name)) || top.contains(&name) || made.contains(&name) || crate::tree::is_reserved(&name);
        // (each step with `?.`: a value not there yet is `undefined`, not an error)
        if !taken { out += &format!("const {name} = {};", expr.replace('.', "?.")); made.insert(name); }
        at = stop;
    }
    out += &t[at..];
    out
}

/// The name the first module's file has (limonite knows it, the backend does not): in the chunks' imports of it, and in
/// the chunks' own file names; bin/limonite.mjs puts the real one in its place.
const SPLIT_MAIN: &str = "__limonite_main__";

/// Code splitting (imports.rs `js:split`): for each function a split point names, what only it reaches (and not
/// the first module, `keep`): its chunk. What two chunks both reach goes into the first module (with what it reaches,
/// which both reach too). A split point inside a chunk splits again. A function the first module reaches anyway
/// gets no chunk (its split point resolves at once, `split_resolve`).
fn split_points(all: &HashMap<String, HashSet<String>>, splits: &[(String, Vec<String>)], keep: &mut HashSet<String>, defined: &HashSet<String>) -> Vec<(String, BTreeSet<String>)> {
    let reach = |t: &str, keep: &HashSet<String>| -> BTreeSet<String> {
        let (mut out, mut todo) = (BTreeSet::new(), vec![t.to_string()]);
        while let Some(n) = todo.pop() {
            if keep.contains(&n) || !defined.contains(&n) || !out.insert(n.clone()) { continue }
            if let Some(ids) = all.get(&n) { for i in ids { todo.push(i.clone()) } }
        }
        out
    };
    loop {
        // every split point the program can get to: in the first module, or in a chunk
        let mut targets: Vec<String> = vec![];
        let mut chunks: Vec<(String, BTreeSet<String>)> = vec![];
        let mut seen_owner: HashSet<String> = keep.clone();
        loop {
            let mut more = false;
            for (owner, ts) in splits {
                if !seen_owner.contains(owner) { continue }
                for t in ts {
                    if keep.contains(t) || targets.contains(t) { continue }
                    targets.push(t.clone());
                    let r = reach(t, keep);
                    seen_owner.extend(r.iter().cloned());
                    chunks.push((t.clone(), r));
                    more = true;
                }
            }
            if !more { break }
        }
        // what two chunks reach: the first module's
        let mut count: HashMap<&String, usize> = HashMap::new();
        for (_, r) in &chunks { for x in r { *count.entry(x).or_default() += 1 } }
        let shared: Vec<String> = count.into_iter().filter(|(_, c)| *c > 1).map(|(x, _)| x.clone()).collect();
        if shared.is_empty() { return chunks }
        keep.extend(shared);
    }
}
/// `$split(f)` as the chunk's import when `f` has one (`import("./main.f.js").then((m) => m.f)`), else
/// `Promise.resolve(f)`: the program behaves the same either way
fn split_resolve(t: &str, chunked: &HashSet<String>) -> String {
    let mut o = String::new();
    let mut at = 0;
    while let Some(i) = find_call(t, "$split(", at) {
        let a = i + "$split(".len();
        let mut depth = 1; let mut z = a;
        for (k, c) in t[a..].char_indices() { match c { '(' => depth += 1, ')' => { depth -= 1; if depth == 0 { z = a + k; break } } _ => {} } }
        let f = &t[a..z];
        o += &t[at..i];
        o += &if chunked.contains(f) { format!("import(\"./{SPLIT_MAIN}.{f}.js\").then((m) => m.{f})") } else { format!("Promise.resolve({f})") };
        at = z + 1;
    }
    o += &t[at..];
    o
}
/// `$weak(f);` as `f();` when `f` is kept, else gone.
fn weak_resolve(t: &str, keep: &HashSet<String>, fns: &HashSet<String>) -> String {
    let mut o = String::new();
    for l in t.split_inclusive('\n') {
        let s = l.trim();
        if let Some(f) = s.strip_prefix("$weak(").and_then(|x| x.strip_suffix(");")) {
            if keep.contains(f) || !fns.contains(f) { o += &l.replacen(&format!("$weak({f})"), &format!("{f}()"), 1) }
            continue;
        }
        o += l;
    }
    // (anywhere else: the call, or nothing)
    while let Some(i) = find_call(&o, "$weak(", 0) {
        let a = i + "$weak(".len();
        let z = o[a..].find(')').map(|z| z + a).unwrap_or(o.len());
        let f = o[a..z].to_string();
        o.replace_range(i..(z + 1).min(o.len()), &if keep.contains(&f) || !fns.contains(&f) { format!("{f}()") } else { "undefined".into() });
    }
    o
}
/// Text with the merged names (`merge_same`) replaced.
fn rename_merged(t: &str, map: &HashMap<String, String>) -> String {
    if map.is_empty() { return t.to_string() }
    let mut o = String::with_capacity(t.len());
    let mut at = 0;
    for (a, z, p, q) in ident_spans(t) {
        let Some(r) = map.get(&t[a..z]) else { continue };
        if p == '.' || (q == ':' && matches!(p, '{' | ',')) { continue }
        o += &t[at..a]; o += r; at = z;
    }
    o += &t[at..];
    o
}

pub fn idents(s: &str) -> HashSet<String> {
    let mut out = HashSet::new(); let mut cur = String::new(); let mut quote: Option<char> = None; let mut esc = false;
    let mut depth: Vec<usize> = vec![]; // template nesting
    let mut braces = 0usize;
    for c in s.chars() {
        if let Some(q) = quote {
            if esc { esc = false } else if c == '\\' { esc = true } else if c == q { quote = None }
            else if q == '`' && c == '{' && cur == "$" { quote = None; depth.push(braces); braces += 1; cur.clear() }
            if quote.is_some() && q == '`' { cur = if c == '$' { "$".into() } else { String::new() } }
            continue;
        }
        if c.is_alphanumeric() || c == '_' || c == '$' { cur.push(c); continue }
        if !cur.is_empty() { out.insert(std::mem::take(&mut cur)); }
        match c { '"' | '`' => quote = Some(c), '{' => braces += 1, '}' => { braces = braces.saturating_sub(1); if depth.last() == Some(&braces) { depth.pop(); quote = Some('`') } } _ => {} }
    }
    if !cur.is_empty() { out.insert(cur); }
    out
}

/// The module for a program (`main`, run when the module loads) and/or a library's JS exports (exports.rs); with the
/// TypeScript declarations of the exports.
pub fn compile<'tcx>(tcx: TyCtxt<'tcx>, main: Option<DefId>, exported: &[crate::exports::Export], runtime: &str) -> (String, String) {
    let out = compile_passes(tcx, main, exported, runtime);
    emit_warnings(tcx);
    out
}
thread_local! {
    /// the last pass's warnings (each pass replaces them: only the one whose output is kept is said), and how many
    /// unsupported pieces were in other code
    static LAST_WARNINGS: std::cell::RefCell<(Vec<(rustc_span::Span, String)>, usize)> = Default::default();
}
/// The warnings of the pass whose output is the module, each once. `LIMONITE_WARN=0`: none.
fn emit_warnings(tcx: TyCtxt<'_>) {
    let (ws, others) = LAST_WARNINGS.with(|w| std::mem::take(&mut *w.borrow_mut()));
    if !crate::warn::enabled() { return }
    let mut seen = std::collections::HashSet::new();
    for (sp, m) in ws { if seen.insert((sp, m.clone())) { tcx.dcx().span_warn(sp, m); } }
    if others > 0 { tcx.dcx().warn(format!("limonite: {others} function{} in dependencies or std {} code the JS output doesn't support; it throws if it runs (JS_ZOMBIES=1 lists them)", if others == 1 { "" } else { "s" }, if others == 1 { "has" } else { "have" })); }
}
fn compile_passes<'tcx>(tcx: TyCtxt<'tcx>, main: Option<DefId>, exported: &[crate::exports::Export], runtime: &str) -> (String, String) {
    use crate::rcfree;
    // Rc counts skipped where nothing can observe them (rcfree.rs): a pass that only finds every function, the choice
    // from what they show, then the real pass, whose own functions are checked against the choice it was made with
    if let Some(off) = rcfree::off_reason(tcx) {
        let (out, f) = compile_pass(tcx, main, exported, runtime, None, false, Some(off), false, None);
        rcfree::report(tcx, &f, &Default::default());
        return out;
    }
    let (_, mut facts) = compile_pass(tcx, main, exported, runtime, None, true, None, false, None);
    // references to plain values whose address is needed (refaddr.rs; docs/REFERENCES.md): the whole program's
    // choice, from what the functions show; a pass whose own functions change it is done again
    let exported_defs: rustc_data_structures::fx::FxHashSet<DefId> = exported.iter().map(|e| e.def).collect();
    let make_plan = |facts: &rcfree::Facts<'tcx>| {
        let cx = Cx::new(tcx);
        let (p, wanted) = crate::refaddr::plan(&cx, &facts.refs, &exported_defs);
        if std::env::var_os("JS_REF_REPORT").is_some() { crate::refaddr::report(&cx, &facts.refs, &p, &wanted, &exported_defs) }
        std::rc::Rc::new(p)
    };
    let mut ref_plan = if crate::refaddr::full() { Some(make_plan(&facts)) } else { None };
    let mut free = rcfree::eligible(tcx, &facts, None);
    // TypeIds shared, one array per type, when no function the program has can write one in place (rep.rs
    // `type_id_writes`); a pass that finds one after all is done again without (its own functions are scanned too)
    let mut share = !facts.type_id_written && std::env::var_os("JS_COPY_TYPE_IDS").is_none();
    for pass in 2..6 {
        let (out, f) = compile_pass(tcx, main, exported, runtime, Some(free.clone()), false, None, share, ref_plan.clone());
        facts.merge(f);
        let again = rcfree::eligible(tcx, &facts, Some(&free));
        let share_again = share && !facts.type_id_written;
        let plan_again = if ref_plan.is_some() { Some(make_plan(&facts)) } else { None };
        let plan_same = match (&ref_plan, &plan_again) { (Some(a), Some(b)) => **a == **b, (None, None) => true, _ => false };
        ref_plan = plan_again;
        if again.len() == free.len() && share_again == share && plan_same {
            if std::env::var_os("JS_RC_REPORT").is_some() { eprintln!("rc counts: {pass} passes") }
            rcfree::report(tcx, &facts, &free);
            return out;
        }
        free = again;
        share = share_again;
    }
    compile_pass(tcx, main, exported, runtime, None, false, Some("no stable choice".into()), false, None).0
}

/// One pass over everything reachable: with `free`, the Rc payloads whose counts are skipped; `discover`: only find the
/// functions. Returns the module and what its functions showed (rcfree.rs).
/// The identifiers every `js:` foreign function of the program's crates means as globals (imports.rs `js_idents`)
fn template_globals(tcx: TyCtxt<'_>) -> HashSet<String> {
    let mut out = HashSet::new();
    for cnum in std::iter::once(rustc_hir::def_id::LOCAL_CRATE).chain(tcx.crates(()).iter().copied()) {
        for (_, fm) in tcx.foreign_modules(cnum).iter() {
            for &d in &fm.foreign_items {
                if !matches!(tcx.def_kind(d), rustc_hir::def::DefKind::Fn) { continue }
                if let Some(s) = tcx.codegen_fn_attrs(d).symbol_name { if let Some(k) = s.as_str().strip_prefix("js:") { out.extend(crate::imports::js_idents(k)) } }
            }
        }
    }
    out
}
fn compile_pass<'tcx>(tcx: TyCtxt<'tcx>, main: Option<DefId>, exported: &[crate::exports::Export], runtime: &str, free: Option<rustc_data_structures::fx::FxHashSet<ty::Ty<'tcx>>>, discover: bool, off: Option<String>, share_type_ids: bool, ref_plan: Option<std::rc::Rc<crate::refaddr::Plan<'tcx>>>) -> ((String, String), crate::rcfree::Facts<'tcx>) {
    crate::js::STATICS.with(|s| s.borrow_mut().clear());
    FIXED.with(|x| x.borrow_mut().clear());
    COPY.with(|x| x.borrow_mut().clear());
    let mut cx = Cx::new(tcx);
    // what JS templates mean as globals: no module-level name takes one (imports.rs `js_idents`)
    cx.names.borrow_mut().extend(template_globals(tcx));
    cx.discover = discover;
    cx.share_type_ids = share_type_ids;
    cx.ref_plan = ref_plan;
    *cx.rc_free.borrow_mut() = free;
    cx.rc_facts.borrow_mut().off = off;
    let m = main.map(|main| cx.fn_name(Instance::mono(tcx, main)));
    // `[Symbol.dispose]` only for a class whose value's drop does something a program can see (its class marker's
    // result, PhantomData<S>, names the struct). Judged with every Rc count kept: what a class offers JS does not
    // depend on which counts the rest of the program lets this output skip (rcfree.rs; its dispose may do nothing).
    let free = cx.rc_free.borrow_mut().take();
    let disposable: HashSet<String> = exported.iter().filter(|e| e.kind == "class").filter(|e| {
        let out = tcx.instantiate_bound_regions_with_erased(tcx.fn_sig(e.def).instantiate_identity().skip_norm_wip()).output();
        matches!(out.kind(), ty::Adt(_, a) if a.types().next().is_some_and(|t| cx.drop_matters(t)))
    }).map(|e| e.class.clone()).collect();
    *cx.rc_free.borrow_mut() = free;
    let exported: Vec<crate::exports::Export> = exported.iter().filter(|e| e.kind != "dispose" || disposable.contains(&e.class)).cloned().collect();
    let exported = &exported[..];
    // the Rust functions JS calls (class and enum markers only carry their descriptor)
    let called: Vec<&crate::exports::Export> = exported.iter().filter(|e| !matches!(e.kind.as_str(), "class" | "enum")).collect();
    let shims: Vec<String> = called.iter().map(|e| cx.fn_name(Instance::mono(tcx, e.def))).collect();
    // `fn main() -> Result<..>`: report it as std does
    let ret = main.map(|main| tcx.instantiate_bound_regions_with_erased(tcx.fn_sig(main).instantiate_identity().skip_norm_wip()).output());
    let report = if ret.is_none_or(|r| r.is_unit()) { None } else { let ret = ret.unwrap();
        let t = tcx.require_lang_item(rustc_attr_ir::lang_items::LangItem::Termination, rustc_span::DUMMY_SP);
        let d = tcx.associated_items(t).in_definition_order().find(|i| i.is_fn()).unwrap().def_id;
        let ret = tcx.normalize_erasing_regions(cx.env, ty::Unnormalized::new_wip(tcx.erase_and_anonymize_regions(ret)));
        Some(cx.fn_name(Instance::expect_resolve(tcx, cx.env, d, tcx.mk_args(&[ret.into()]), rustc_span::DUMMY_SP)))
    };
    // std's own start-up and cleanup, around main as `lang_start` does (without its catch_unwind: panics abort here).
    // `rt::init` records the main thread, which gives it its name; `rt::cleanup` flushes std's stdout.
    let rt_fn = |name: &str| {
        let start = tcx.lang_items().start_fn()?;
        let module = tcx.parent(start);
        tcx.module_children(module).iter().find(|c| c.ident.name.as_str() == name).and_then(|c| c.res.opt_def_id())
            .filter(|d| matches!(tcx.def_kind(*d), rustc_hir::def::DefKind::Fn) && tcx.generics_of(*d).count() == 0)
            .map(|d| cx.fn_name(Instance::mono(tcx, d)))
    };
    let (rt_init, rt_cleanup) = if main.is_some() { (rt_fn("init"), rt_fn("cleanup")) } else { (None, None) };
    // where the program starts, for the call graph (`limonite size --why`)
    let graph_roots: Vec<String> = m.iter().chain(&shims).chain(&rt_init).chain(&rt_cleanup).chain(&report).cloned().collect();
    // Memory in the JS output never comes from the global allocator: Vec, Box and String are JS arrays and objects, and
    // raw allocations are the runtime's. A custom one (an allocation counter, an arena) is never called; say so once,
    // for the program itself.
    if tcx.entry_fn(()).is_some() && matches!(tcx.allocator_kind(()), Some(rustc_ast::expand::allocator::AllocatorKind::Global)) {
        tcx.dcx().warn("limonite: the program's #[global_allocator] is never called: in the JS output, Vec, Box, String and raw allocations are JS values and the runtime's memory, which do not go through it");
    }
    let mut funs: Vec<(String, Out)> = vec![];
    // (a crash compiling one function makes it a stub that throws; where the backend panicked goes in its message)
    thread_local! { static CRASH_AT: std::cell::RefCell<String> = Default::default(); }
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|info| CRASH_AT.with(|c| *c.borrow_mut() = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default())));
    loop {
        let Some(i) = cx.queue.borrow_mut().pop_front() else { break };
        let name = cx.fns.borrow()[&i].clone();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| function(&cx, i, &name)));
        let r = match r { Ok(r) => r, Err(e) => Err(format!("backend crash: {}{}", e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default(), CRASH_AT.with(|c| c.take()))) };
        let out = match r {
            Ok(t) => t,
            Err(e) => {
                cx.zombies.borrow_mut().push(format!("{e} (in {name})"));
                // (the whole function: said at it, when it is the program's own)
                cx.warn_user(tcx.def_span(i.def_id()), format!("limonite: not supported in the JS output yet: {e}; this function throws if it runs"));
                Out::Text(format!("function {name}() {{\n  $unsupported({});\n}}\n", tree::escape(&e)))
            }
        };
        funs.push((name, out));
        if funs.len() > 200000 { tcx.dcx().fatal("too many functions (over 200,000: a runaway?)") }
    }
    std::panic::set_hook(prev_hook);
    if discover { return ((String::new(), String::new()), { let mut f = cx.rc_facts.take(); f.refs = cx.ref_facts.take(); f }) }
    {
        let local: HashSet<String> = cx.fns.borrow().iter().filter(|(i, _)| i.def_id().is_local() && !tcx.is_closure_like(i.def_id())).map(|x| x.1.clone()).collect();
        let mut other: HashMap<String, usize> = HashMap::new();
        for (_, e) in cx.defs.borrow().iter() { e.walk(&mut |x| if let E::Glob(g) = x { *other.entry(g.clone()).or_default() += 2 }) }
        if let Some(r) = &report { *other.entry(r.clone()).or_default() += 2 }
        // called from the export code, outside the functions
        for s in &shims { *other.entry(s.clone()).or_default() += 2 }
        for n in rt_init.iter().chain(&rt_cleanup) { *other.entry(n.clone()).or_default() += 2 }
        // (a build with source maps keeps each function its own, so stepping follows the Rust)
        if !crate::js::no_opt() && !cx.source_map {
            crate::inline::calls(&mut funs, &|n| local.contains(n), &other);
            crate::inline::arrows(&mut funs);
            crate::inline::calls(&mut funs, &|n| local.contains(n), &other);
            crate::inline::arrows(&mut funs);
            crate::inline::exprs(&mut funs, &|n| local.contains(n));
        }
        crate::inline::merge_async_wrappers(&mut funs);
        // field names that always mean a 64-bit integer
        let mut big: HashMap<String, Option<bool>> = HashMap::new();
        for (t, _) in cx.classes.borrow().iter() {
            let vs: Vec<_> = if let ty::Adt(a, _) = t.kind() { a.variants().indices().collect() } else { vec![FIRST_VARIANT] };
            for v in vs { for (n, ft) in cx.fields(*t, v) { if !cx.sized(ft) || cx.void(ft) { continue } let k = match cx.kind(cx.peel(ft)) { Kind::Big(64, s) => Some(s), _ => None }; let e = big.entry(n).or_insert(k); if *e != k { *e = None } } }
        }
        // names the runtime's own classes use are never safe to guess from
        const RT: &[&str] = &["b", "o", "len", "i", "e", "js", "$v", "p", "vt", "k", "a", "cap", "_b", "_n", "n", "d", "size", "from", "buf", "u8", "dv", "vals", "$tag"];
        let big: HashMap<String, bool> = big.into_iter().filter(|(n, _)| !RT.contains(&n.as_str())).filter_map(|(n, k)| k.map(|k| (n, k))).collect();
        // (one round of pairs.rs only: a second would put its own uses of the 8-byte buffer between the first round's
        // writes to it and its reads)
        for (_, o) in funs.iter_mut() { if let Out::Fun(f) = o { f.big_fields = big.clone(); if crate::pairs::pairs(f) { optimize(f) } } }
        // u64 fields of plain structs as two halves (fields64.rs): names only in plain struct classes, never used by name
        if std::env::var_os("JS_NO_SPLIT64").is_none() {
            let mut only_structs: HashMap<String, bool> = big.clone();
            for (t, c) in cx.classes.borrow().iter() {
                let plain = cx.kind(*t) == Kind::Struct && !c.raw && !c.offs && !c.blank && !matches!(t.kind(), ty::Coroutine(..));
                let vs: Vec<_> = if let ty::Adt(a, _) = t.kind() { a.variants().indices().collect() } else { vec![FIRST_VARIANT] };
                for v in vs { for (n, _) in cx.fields(*t, v) { if !plain { only_structs.remove(&n); } } }
            }
            let mut ex: HashSet<String> = HashSet::new();
            for (_, o) in funs.iter() { if let Out::Fun(f) = o { crate::fields64::exclusions(f, &only_structs, &mut ex) } }
            for (_, e) in cx.defs.borrow().iter() { crate::fields64::exclusions_e(e, &only_structs, &mut ex) }
            for e in cx.inits.borrow().iter() { crate::fields64::exclusions_e(e, &only_structs, &mut ex) }
            for n in ex { only_structs.remove(&n); }
            // a function kept as text (a constructor function) may name fields too
            if funs.iter().any(|(_, o)| matches!(o, Out::Text(_))) { let texts: String = funs.iter().filter_map(|(_, o)| if let Out::Text(t) = o { Some(t.clone()) } else { None }).collect(); only_structs.retain(|n, _| !texts.contains(&format!(".{n}")) && !texts.contains(&format!("\"{n}\""))); }
            for (_, o) in funs.iter_mut() { if let Out::Fun(f) = o { crate::fields64::split(f, &only_structs); crate::fields64::scratch_cleanup(f); } }
            *cx.split64.borrow_mut() = only_structs;
        }
    }
    // functions too large for V8 to optimize
    if !crate::js::no_opt() {
        let mut parts = vec![];
        for (_, o) in funs.iter_mut() { if let Out::Fun(f) = o { parts.extend(crate::split::split(f)) } }
        for p in parts { funs.push((p.name.clone(), Out::Fun(p))) }
    }
    // constructor arguments that are the same literal at every `new C(..)` (a node's 45 fields, most of them null at
    // every creation site): set in C's constructor instead (`class_text`)
    if !crate::js::no_opt() {
        for _ in 0..8 { let cs: Vec<_> = cx.classes.borrow().iter().map(|(t, c)| (*t, c.clone())).collect(); for (t, c) in &cs { class_text(&cx, *t, c); } }
        fixed_ctor_args(&cx, &mut funs);
        clone_calls(&cx, &mut funs);
        hoist_strs(&cx, &mut funs);
    }
    let mut locals: HashMap<String, HashSet<String>> = HashMap::new();
    let fns: Vec<(String, String)> = funs.into_iter().map(|(n, o)| { let t = match o { Out::Text(t) => t, Out::Fun(mut f) => match tree::finish_func_locals(&mut f) { Ok((t, l)) => { locals.insert(n.clone(), l); t } Err(e) => { cx.zombies.borrow_mut().push(format!("{e} (in {n})")); format!("function {n}() {{\n  $unsupported({});\n}}\n", tree::escape(&e)) } } }; (n, t) }).collect();
    // (source maps) a closure's captured values by their Rust names (cg.rs): `const draft = t1.draft;`, unless the name
    // is one of the function's own variables or a top-level name (then nothing: the value stays where it is)
    let fns: Vec<(String, String)> = if cx.source_map {
        let top: HashSet<String> = fns.iter().map(|f| f.0.clone()).chain(cx.classes.borrow().values().map(|c| c.name.clone())).chain(cx.defs.borrow().iter().map(|d| d.0.clone())).collect();
        fns.into_iter().map(|(n, t)| { let t = debug_aliases(&t, locals.get(&n), &top); (n, t) }).collect()
    } else { fns };
    // the formatter constructor used by the runtime
    let mut extra: Vec<(String, String)> = vec![];
    if let Some(t) = *cx.fmt.borrow() {
        let fs = cx.fields(t, FIRST_VARIANT);
        let of = fs.iter().find(|f| f.0 == "options").unwrap().1;
        let args: Vec<String> = fs.iter().filter(|f| !cx.void(f.1)).map(|f| if f.0 == "options" { format!("new {}({})", cx.class(of), cx.fields(of, FIRST_VARIANT).iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(", ")) } else { "buf".into() }).collect();
        let wt = crate::shims::fmt_trait(tcx, "Write").unwrap();
        let ms: Vec<String> = tcx.associated_items(wt).in_definition_order().filter(|i| i.is_fn()).map(|i| (i.name().to_string(), cx.method(i.def_id))).map(|(n, m)| match n.as_str() {
            "write_str" => format!("{m}: (p, s) => ((p.s += $str(s)), 0)"), "write_char" => format!("{m}: (p, c) => ((p.s += $char(c)), 0)"), _ => format!("{m}: (p, a) => ((p.s += a), 0)") }).collect();
        extra.push(("$sink".into(), format!("const $sink = {{ {} }};\n", ms.join(", "))));
        extra.push(("$formatter".into(), format!("const $formatter = (buf, flags, width, precision) => new {}({});\n", cx.class(t), args.join(", "))));
        // format_args! the optimizer did not turn into a template (JS_NOOPT, JS_SKIP): its pieces at run time
        // (a width or precision `"@k"` is argument k's value: Argument::from_usize is the number itself)
        // (piece after piece, as `$f` does: a Display's Err stops it, with the text before it, rt.js)
        extra.push(("$args".into(), "const $args = (ps, a) => {\n  const n = (x) => (typeof x === \"string\" ? a[x.slice(1)] : x);\n  const strs = [\"\"], vals = [];\n  for (const p of ps) {\n    if (typeof p === \"string\") strs[strs.length - 1] += p;\n    else { vals.push(Array.isArray(p) ? $show(a[p[0]].v, a[p[0]].f, p[1], n(p[2]), n(p[3])) : $show(a[p].v, a[p].f)); strs.push(\"\"); }\n  }\n  return $f(strs, ...vals);\n};\n".into()));
        // a Display's Err: what it wrote, as a stop for `$f` (rt.js `$fmtStop`); after one, nothing more is formatted
        extra.push(("$show".into(), "const $show = (v, f, flags = 0x60000020, width = 0, precision = 0) => {\n  if ($fmtSkipping()) return \"\";\n  const p = { s: \"\" };\n  if (f(v, $formatter(new Dyn(p, $sink), flags, width, precision)) === 1) return $fmtStop(p.s);\n  return p.s;\n};\n".into()));
    }
    if let Some(t) = *cx.loc_ty.borrow() {
        extra.push(("$mkLoc".into(), format!("const $mkLoc = (s) => {{\n  const m = /^(.*):(\\d+):(\\d+)$/.exec(s);\n  return new {}($s(m[1]), Number(m[2]), Number(m[3]));\n}};\n", cx.class(t))));
    }
    // class bodies may ask for more clones, so print until stable
    for _ in 0..8 { let cs: Vec<_> = cx.classes.borrow().iter().map(|(t, c)| (*t, c.clone())).collect(); for (t, c) in &cs { class_text(&cx, *t, c); } }
    let cs: Vec<(Ty<'tcx>, Class)> = cx.classes.borrow().iter().map(|(t, c)| (*t, c.clone())).collect();
    let classes: Vec<(String, String)> = cs.into_iter().map(|(t, c)| (c.name.clone(), class_text(&cx, t, &c))).collect();
    let mut defs: Vec<(String, String)> = cx.defs.borrow().iter().map(|(n, e)| (n.clone(), format!("const {n} = {};\n", print_e(e)))).collect();
    // functions and classes whose text is the same but for their own name: one of them serves for all
    let (mut fns, mut classes) = (fns, classes);
    let mut merged: HashMap<String, String> = HashMap::new();
    if !crate::js::no_opt() && !cx.source_map {
        let fixed: HashSet<String> = m.iter().chain(&shims).chain(&rt_init).chain(&rt_cleanup).chain(&report).cloned().collect();
        merged = merge_same(&mut fns, &mut classes, &mut defs, &mut extra, &fixed);
    }
    // keep only what main reaches
    let mut all: HashMap<String, HashSet<String>> = HashMap::new();
    // `$weak(f)` (imports.rs `js:weak`) is not a reference to `f`: decided below
    let mut weak: Vec<(String, Vec<String>)> = vec![];
    let fn_names: HashSet<String> = fns.iter().map(|f| f.0.clone()).collect();
    // `$split(f)` (imports.rs `js:split`) is not one either: `f` goes into a chunk of its own (below)
    let mut splits: Vec<(String, Vec<String>)> = vec![];
    for (n, t) in fns.iter().chain(&defs).chain(&extra).chain(&classes) {
        let (ts, rest) = weak_calls(t, &fn_names);
        let (ss, rest) = marker_calls(&rest, "$split(", &fn_names);
        if !ss.is_empty() { splits.push((n.clone(), ss)) }
        let mut ids = refs(&rest);
        if let Some(l) = locals.get(n) { ids.retain(|i| !l.contains(i)) }
        all.insert(n.clone(), ids);
        if !ts.is_empty() { weak.push((n.clone(), ts)) }
    }
    let mut keep: HashSet<String> = HashSet::new();
    let mut todo: Vec<String> = m.iter().cloned().chain(shims.iter().cloned()).collect();
    todo.extend(report.clone());
    let mut rt: BTreeSet<String> = BTreeSet::new();
    let exports: HashSet<String> = runtime.lines().filter_map(|l| l.strip_prefix("export ")).filter_map(|l| l.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).filter(|w| !matches!(*w, "class" | "const" | "function" | "let" | "")).next().map(|s| s.to_string())).collect();
    while let Some(n) = todo.pop() {
        // std's start-up and cleanup are added below, only if needed (a local variable may share their name)
        if rt_init.as_ref() == Some(&n) || rt_cleanup.as_ref() == Some(&n) { continue }
        if !keep.insert(n.clone()) { continue }
        if let Some(ids) = all.get(n.as_str()) { for i in ids { if all.contains_key(i.as_str()) { todo.push(i.clone()) } else if exports.contains(i) { rt.insert(i.clone()); } } }
    }
    // `js:weak`: a module's `install`, kept (and called) only when the program uses something else of that module (a
    // function or a static whose path is in it), as a bundler keeps a module only when something imports from it.
    // Its module: the one the install function is in. Until no more are kept: one module's install may use another.
    if !weak.is_empty() {
        let mut paths: HashMap<String, String> = cx.fns.borrow().iter().map(|(i, n)| (n.clone(), crate::overlay::path(tcx, i.def_id()))).collect();
        for (d, n) in cx.statics.borrow().iter() { paths.insert(n.clone(), crate::overlay::path(tcx, *d)); }
        loop {
            let mut more: Vec<String> = vec![];
            for (owner, ts) in &weak {
                if !keep.contains(owner) { continue }
                for t in ts {
                    if keep.contains(t) || more.contains(t) { continue }
                    let Some(p) = paths.get(t) else { continue };
                    let pre = format!("{}::", p.rsplit_once("::").map(|x| x.0).unwrap_or(p));
                    if let Some(k) = keep.iter().find(|k| paths.get(*k).is_some_and(|q| q.starts_with(&pre))) {
                        if std::env::var_os("JS_WEAK_REPORT").is_some() {
                            let used: Vec<String> = keep.iter().filter(|k| paths.get(*k).is_some_and(|q| q.starts_with(&pre))).map(|k| format!("{} ({k})", paths[k])).collect();
                            eprintln!("js:weak: {p} runs: its module is used: {}", used.join(", "));
                        }
                        let _ = k;
                        more.push(t.clone())
                    }
                }
            }
            if more.is_empty() { break }
            todo.extend(more);
            while let Some(n) = todo.pop() {
                if rt_init.as_ref() == Some(&n) || rt_cleanup.as_ref() == Some(&n) { continue }
                if !keep.insert(n.clone()) { continue }
                if let Some(ids) = all.get(n.as_str()) { for i in ids { if all.contains_key(i.as_str()) { todo.push(i.clone()) } else if exports.contains(i) { rt.insert(i.clone()); } } }
            }
        }
    }
    for f in fns.iter_mut() { if f.1.contains("$weak(") { f.1 = weak_resolve(&f.1, &keep, &fn_names) } }
    // std's start-up and cleanup only when the program uses what they set up: the main thread's name, std's stdout
    // decided by the statics they set up, which survive inlining: the main thread's id, std's stdout buffer
    let uses = |module: &str, name: &str| cx.statics.borrow().iter().any(|(d, n)| keep.contains(n) && tcx.item_name(*d).as_str() == name && crate::overlay::path(tcx, *d).contains(module));
    let rt_init = rt_init.filter(|_| uses("main_thread", "MAIN"));
    let rt_cleanup = rt_cleanup.filter(|_| uses("stdio", "STDOUT"));
    let mut todo: Vec<String> = rt_init.iter().chain(&rt_cleanup).cloned().collect();
    while let Some(n) = todo.pop() {
        if !keep.insert(n.clone()) { continue }
        if let Some(ids) = all.get(n.as_str()) { for i in ids { if all.contains_key(i.as_str()) { todo.push(i.clone()) } else if exports.contains(i) { rt.insert(i.clone()); } } }
    }
    if m.is_some() { rt.insert("$main".into()); }
    // the exports' classes and functions (exports.rs), and the runtime functions they call
    let (export_js, dts) = {
        let names: HashMap<DefId, String> = called.iter().zip(&shims).map(|(e, s)| (e.def, s.clone())).collect();
        crate::exports::text(exported, &|d| names[&d].clone(), &mut |n| cx.fresh(n))
    };
    for i in idents(&export_js) { if exports.contains(&i) { rt.insert(i); } }
    let mut o = String::new();
    let mut inits: Vec<String> = cx.inits.borrow().iter().map(|e| rename_merged(&format!("{};\n", print_e(e)), &merged)).collect();
    // a test program: before each test, the thread-locals it uses get their initial values again, as on a new thread
    if rt.contains("$testMain") {
        let tl: Vec<String> = cx.thread_locals.borrow().iter().filter(|(n, ..)| keep.contains(n)).map(|(n, v, ind)| if *ind { format!("  {n}.$set({});\n", print_e(v)) } else { format!("  {n}.$v = {};\n", print_e(v)) }).map(|t| rename_merged(&t, &merged)).collect();
        if !tl.is_empty() { rt.insert("$onTest".into()); inits.push(format!("$onTest(() => {{\n{}}});\n", tl.concat())) }
    }
    for t in &inits { keep.extend(idents(t)) }
    // code splitting: each split point's function and what only it reaches, as a module of its own
    let defined: HashSet<String> = fns.iter().chain(&defs).chain(&extra).chain(&classes).map(|x| x.0.clone()).collect();
    let chunks = split_points(&all, &splits, &mut keep, &defined);
    // what moved into the first module (shared by two chunks) brings its runtime names
    for x in keep.iter() { if let Some(ids) = all.get(x) { for i in ids { if !all.contains_key(i.as_str()) && exports.contains(i) { rt.insert(i.clone()); } } } }
    let chunked: HashSet<String> = chunks.iter().map(|c| c.0.clone()).collect();
    for (owner, ts) in &splits {
        for t in ts { if !chunked.contains(t) && (keep.contains(owner) || chunks.iter().any(|c| c.1.contains(owner))) { tcx.dcx().warn(format!("limonite: a split point (js:split) for `{t}` stays in the module that loads first: that module reaches `{t}` another way too")); } }
    }
    for f in fns.iter_mut() { if find_call(&f.1, "$split(", 0).is_some() { f.1 = split_resolve(&f.1, &chunked) } }
    // `$splits`: each split point's function by its `type_name` (what a server knows it rendered), loaded as its split
    // point loads it; when the program asks for it (port::split::preload, before hydrating a server's page)
    if fns.iter().any(|(n, t)| keep.contains(n) && t.contains("$splits")) {
        let by_name: HashMap<String, Instance<'tcx>> = cx.fns.borrow().iter().map(|(i, n)| (n.clone(), *i)).collect();
        let mut rows: BTreeSet<String> = BTreeSet::new();
        for (owner, ts) in &splits {
            if !(keep.contains(owner) || chunks.iter().any(|c| c.1.contains(owner))) { continue }
            for t in ts {
                let Some(i) = by_name.get(t) else { continue };
                let key = rustc_const_eval::util::type_name(tcx, Ty::new_fn_def(tcx, i.def_id(), ty::Binder::dummy(i.args)));
                let load = if chunked.contains(t) { format!("import(\"./{SPLIT_MAIN}.{t}.js\").then((m) => m.{t})") } else { format!("Promise.resolve({t})") };
                rows.insert(format!("  {}: () => {load},\n", tree::escape(&key)));
            }
        }
        defs.push(("$splits".into(), format!("const $splits = {{\n{}}};\n", rows.into_iter().collect::<String>())));
        keep.insert("$splits".into());
    }
    // (the module's start-up code names what it runs: roots of the reference graph, for `limonite size --why`)
    let inits_text = inits.clone();
    let mut by_mod: Vec<(String, Vec<String>)> = vec![];
    for ((m, n), l) in cx.imports.borrow().iter() { if keep.contains(l) || fns.iter().chain(&defs).any(|(f, t)| keep.contains(f) && idents(t).contains(l)) { let x = if n == l { n.clone() } else { format!("{n} as {l}") }; match by_mod.iter_mut().find(|b| b.0 == *m) { Some(b) => b.1.push(x), None => by_mod.push((m.clone(), vec![x])) } } }
    for (m, ns) in by_mod { o += &format!("import {{ {} }} from {};\n", ns.join(", "), tree::escape(&m)) }
    // only a program that turns addresses back into pointers (with_exposed_provenance) keeps every placed object findable
    let exposed = rt.contains("$fromExposed");
    if exposed { rt.insert("$trackExposed".into()); }
    o += &format!("import {{ {} }} from \"./rt.js\";\n", rt.into_iter().collect::<Vec<_>>().join(", "));
    if exposed { o += "$trackExposed();\n"; }
    // the program's own functions first, in source order (functions are hoisted: they may come before the classes
    // they use); then each crate's, by crate, Rust's own (core, alloc, std) last; then the classes and constants,
    // which the module's start-up code needs in order
    let local: HashSet<String> = cx.fns.borrow().iter().filter(|(i, _)| i.def_id().is_local()).map(|x| x.1.clone()).collect();
    let spans: HashMap<String, u32> = cx.fns.borrow().iter().filter(|(i, _)| i.def_id().is_local()).map(|(i, n)| (n.clone(), tcx.def_span(i.def_id()).lo().0)).collect();
    let mut user: Vec<&(String, String)> = fns.iter().filter(|f| keep.contains(&f.0) && local.contains(&f.0)).collect();
    user.sort_by_key(|f| spans[&f.0]);
    let this = tcx.crate_name(rustc_hir::def_id::LOCAL_CRATE).to_string();
    if !user.is_empty() { o += &format!("\n// ---- {this}: this program\n") }
    for (_, t) in user { o += "\n"; o += t }
    let krate: HashMap<String, String> = cx.fns.borrow().iter().map(|(i, n)| (n.clone(), match i.def { ty::InstanceKind::Shim(ty::ShimKind::DropGlue(_, Some(t))) => t.ty_adt_def().map(|a| tcx.crate_name(a.did().krate).to_string()).unwrap_or("core".into()), _ => tcx.crate_name(i.def_id().krate).to_string() })).collect();
    let rust_own = |c: &str| matches!(c, "core" | "alloc" | "std" | "compiler_builtins" | "panic_abort" | "panic_unwind" | "hashbrown" | "rustc_std_workspace_core" | "rustc_std_workspace_alloc");
    let mut by_crate: std::collections::BTreeMap<(bool, String), Vec<&(String, String)>> = Default::default();
    for f in fns.iter().filter(|f| keep.contains(&f.0) && !local.contains(&f.0)) {
        let c = krate.get(&f.0).cloned().unwrap_or_else(|| "core".into());
        by_crate.entry((rust_own(&c), c)).or_default().push(f);
    }
    for ((own, c), fs) in by_crate {
        o += &format!("\n// ---- {c}{}\n", if own { " (Rust's standard library)" } else if c == this { ": what Rust generates for this program's types (drops, closures' calls)" } else { "" });
        for (_, t) in fs { o += "\n"; o += t }
    }
    let mut sep = true;
    for (n, t) in &classes { if keep.contains(n) { if sep { o += "\n// ---- classes and constants\n"; sep = false } o += "\n"; o += t } }
    for (n, t) in defs.iter().chain(&extra) { if keep.contains(n) { if sep { o += "\n// ---- classes and constants\n"; sep = false } o += t } }
    if !inits.is_empty() { o += "\n"; for t in inits { o += &t } }
    o += &export_js;
    // the chunks (split_points): each imports what it uses of this module, which exports it
    let mut chunk_out: Vec<(String, String)> = vec![];
    if !chunks.is_empty() {
        let ext: HashMap<String, (String, String)> = cx.imports.borrow().iter().map(|((m, n), l)| (l.clone(), (m.clone(), n.clone()))).collect();
        let mut shared: BTreeSet<String> = BTreeSet::new();
        for (t, items) in &chunks {
            let mut from_main: BTreeSet<String> = BTreeSet::new();
            let mut crt: BTreeSet<String> = BTreeSet::new();
            let mut cext: Vec<(String, Vec<String>)> = vec![];
            for x in items {
                for i in &all[x] {
                    if items.contains(i) { continue }
                    if keep.contains(i) && defined.contains(i) { from_main.insert(i.clone()); }
                    else if let Some((m, n)) = ext.get(i) { let s = if n == i { n.clone() } else { format!("{n} as {i}") }; match cext.iter_mut().find(|e| e.0 == *m) { Some(e) => if !e.1.contains(&s) { e.1.push(s) }, None => cext.push((m.clone(), vec![s])) } }
                    else if exports.contains(i) { crt.insert(i.clone()); }
                }
            }
            shared.extend(from_main.iter().cloned());
            let mut c = String::new();
            if !from_main.is_empty() { c += &format!("import {{ {} }} from \"./{SPLIT_MAIN}.js\";\n", from_main.into_iter().collect::<Vec<_>>().join(", ")) }
            for (m, ns) in cext { c += &format!("import {{ {} }} from {};\n", ns.join(", "), tree::escape(&m)) }
            if !crt.is_empty() { c += &format!("import {{ {} }} from \"./rt.js\";\n", crt.into_iter().collect::<Vec<_>>().join(", ")) }
            for (n, x) in &classes { if items.contains(n) { c += "\n"; c += x } }
            for (n, x) in defs.iter().chain(&extra) { if items.contains(n) { c += x } }
            for (n, x) in fns.iter() { if items.contains(n) { c += "\n"; c += x } }
            c += &format!("\nexport {{ {t} }};\n");
            chunk_out.push((format!("{SPLIT_MAIN}.{t}.js"), c));
        }
        o += &format!("\nexport {{ {} }};\n", shared.into_iter().collect::<Vec<_>>().join(", "));
    }
    if let Some(m) = m {
        let call = match &report { None => format!("{m}()"), Some(r) => format!("{r}({m}())") };
        o += &if rt_init.is_none() && rt_cleanup.is_none() {
            match report { None => format!("\n$main({m});\n"), Some(_) => format!("\n$main(() => {call});\n") }
        } else {
            let i = rt_init.map(|i| format!("  {i}(0, null, 0);\n")).unwrap_or_default();
            let c = rt_cleanup.map(|c| format!("  {c}();\n")).unwrap_or_default();
            format!("\n$main(() => {{\n{i}  const code = {call};\n{c}  return code;\n}});\n")
        };
    }
    // which crate each kept piece of output came from, for `limonite size`
    if let Some(dir) = std::env::var_os("JS_REPORT") {
        let mut by: HashMap<String, (usize, String)> = HashMap::new();
        let krate = |d: DefId| tcx.crate_name(d.krate).to_string();
        let owner: HashMap<String, String> = cx.fns.borrow().iter().map(|(i, n)| (n.clone(), match i.def { ty::InstanceKind::Shim(ty::ShimKind::DropGlue(_, Some(t))) => t.ty_adt_def().map(|a| krate(a.did())).unwrap_or("core".into()), _ => krate(i.def_id()) })).collect();
        let cl: HashMap<String, String> = cx.classes.borrow().iter().map(|(t, c)| (c.name.clone(), t.ty_adt_def().map(|a| krate(a.did())).unwrap_or("core".into()))).collect();
        let keep: HashSet<String> = keep.iter().cloned().chain(chunks.iter().flat_map(|c| c.1.iter().cloned())).collect();
        for (n, t) in fns.iter().chain(&classes).chain(&defs).chain(&extra) {
            if !keep.contains(n) { continue }
            let c = owner.get(n).or(cl.get(n)).cloned().unwrap_or_else(|| "(constants)".into());
            let e = by.entry(c).or_default(); e.0 += t.len(); e.1 += t;
        }
        let rows: Vec<String> = by.into_iter().map(|(c, (n, t))| format!("{{\"crate\":{},\"bytes\":{},\"text\":{}}}", tree::escape(&c), n, tree::escape(&t))).collect();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(std::path::Path::new(&dir).join(format!("{}.json", tcx.crate_name(rustc_hir::def_id::LOCAL_CRATE))), format!("[{}]", rows.join(",")));
        // the reference graph (`limonite size --why`): what the output keeps, as `keep` was decided above (each kept
        // function, static, vtable or class, and the names its text refers to), with each one's bytes, crate, path
        // and source location (a static or a class: its name)
        let sm = tcx.sess.source_map();
        let names: Vec<&str> = all.keys().map(|n| n.as_str()).filter(|n| keep.contains(*n)).collect();
        let text_len: HashMap<&str, usize> = fns.iter().chain(&classes).chain(&defs).chain(&extra).map(|(n, t)| (n.as_str(), t.len())).collect();
        let fn_info: HashMap<String, (String, String)> = cx.fns.borrow().iter().map(|(i, n)| {
            let d = i.def_id();
            let l = sm.lookup_char_pos(tcx.def_span(d).lo());
            (n.clone(), (tcx.def_path_str(d), format!("{}:{}", l.file.name.prefer_local_unconditionally(), l.line)))
        }).collect();
        let info: Vec<String> = names.iter().map(|n| {
            let (p, loc) = fn_info.get(*n).cloned().unwrap_or_else(|| (n.to_string(), String::new()));
            let c = owner.get(*n).or(cl.get(*n)).cloned().unwrap_or_else(|| "(constants)".into());
            format!("{}:{{\"bytes\":{},\"crate\":{},\"path\":{},\"loc\":{}}}", tree::escape(n), text_len.get(*n).copied().unwrap_or(0), tree::escape(&c), tree::escape(&p), tree::escape(&loc))
        }).collect();
        let mut es: Vec<String> = vec![];
        for n in &names { if let Some(ids) = all.get(*n) { for i in ids { if keep.contains(i.as_str()) && all.contains_key(i.as_str()) && i.as_str() != *n { es.push(format!("[{},{}]", tree::escape(n), tree::escape(i))) } } } }
        let mut roots: Vec<String> = graph_roots.clone();
        roots.extend(chunks.iter().map(|c| c.0.clone()));
        for t in &inits_text { for i in idents(t) { if keep.contains(&i) && all.contains_key(i.as_str()) { roots.push(i) } } }
        let rs: Vec<String> = roots.iter().map(|r| tree::escape(r)).collect();
        let _ = std::fs::write(std::path::Path::new(&dir).join(format!("{}.graph.json", tcx.crate_name(rustc_hir::def_id::LOCAL_CRATE))),
            format!("{{\"fns\":{{{}}},\"roots\":[{}],\"edges\":[{}]}}", info.join(","), rs.join(","), es.join(",")));
    }
    if std::env::var_os("JS_ZOMBIES").is_some() { for z in cx.zombies.borrow().iter() { eprintln!("unsupported: {z}") } }
    // (this pass's warnings, for `compile` to say if this pass's output is the one kept)
    {
        let ws = cx.warnings.take();
        let others = cx.zombies.borrow().len().saturating_sub(ws.iter().filter(|w| w.1.starts_with("limonite: not supported")).count());
        LAST_WARNINGS.with(|w| *w.borrow_mut() = (ws, others));
    }
    // (source maps) the locations the markers name, for limonite (it turns markers into each module's map)
    if cx.source_map {
        let locs = cx.locs.borrow();
        if !locs.0.is_empty() { o += &format!("\n//limonite:locs [{}]\n", locs.0.iter().map(|l| tree::escape(l)).collect::<Vec<_>>().join(",")) }
    }
    // the chunks after the module, and a last line saying where each is (bin/limonite.mjs writes them out)
    if !chunk_out.is_empty() {
        let mut index = vec![];
        for (f, t) in &chunk_out { o += t; index.push(format!("{}:{}", tree::escape(f), t.len())) }
        o += &format!("\n//limonite:chunks {{{}}}\n", index.join(","));
    }
    ((o, dts), { let mut f = cx.rc_facts.take(); f.refs = cx.ref_facts.take(); f })
}
