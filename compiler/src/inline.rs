//! Puts the bodies of closures back into the arrow functions that use them.
use crate::cg::Out;
use crate::js::*;
use std::collections::HashMap;

/// Inside arrows: replaces calls to one-expression functions, and takes apart structs that are only read.
fn tidy_arrows(f: &mut Func, exprs: &HashMap<String, (Vec<V>, E, usize)>) -> bool {
    let fields = f.fields.clone();
    let mut ch = false;
    let mut go = |e: &mut E| e.walk_mut(&mut |x| {
        let E::Arrow(_, body, r) = x else { return };
        let mut each = |y: &mut E| y.walk_mut(&mut |z| if let E::Call(g, args) = z { if let E::Glob(g) = &**g { if let Some((ps, e, _)) = exprs.get(g) {
            if ps.len() == args.len() && args.iter().all(|a| matches!(a, E::Var(_)) || a.is_lit()) {
                let m: HashMap<V, E> = ps.iter().copied().zip(args.iter().cloned()).collect();
                let mut e = e.clone(); e.walk_mut(&mut |q| if let E::Var(v) = q { if let Some(a) = m.get(v) { *q = a.clone() } });
                *z = e; ch = true;
            }
        } } });
        for s in body.iter_mut() { match s { S::Let(_, Some(e), _) | S::Expr(e) => each(e), S::Assign(l, e) => { for k in l.kids_mut() { each(k) } each(e) } _ => {} } }
        if let Some(r) = r { each(r) }
        let lets: Vec<(V, String, Vec<E>)> = body.iter().filter_map(|s| match s { S::Let(v, Some(E::New(c, a)), true) if fields.contains_key(c) && a.iter().all(|x| matches!(x, E::Var(_)) || x.is_lit()) => Some((v[0], c.clone(), a.clone())), _ => None }).collect();
        for (v, c, a) in lets {
            let fs = &fields[&c];
            let mut rep = |y: &mut E| y.walk_mut(&mut |z| if let E::Mem(o, n) = z { if **o == E::Var(v) { if let Some(i) = fs.iter().position(|q| q == n) { *z = a[i].clone(); } } });
            for s in body.iter_mut() { match s { S::Let(w, Some(e), _) if w[0] != v => rep(e), S::Expr(e) => rep(e), S::Assign(l, e) => { for k in l.kids_mut() { rep(k) } rep(e) } _ => {} } }
            if let Some(r) = r { rep(r) }
            let used: usize = body.iter().map(|s| match s { S::Let(w, Some(e), _) if w[0] != v => e.count(v), S::Expr(e) => e.count(v), S::Assign(l, e) => l.count(v) + e.count(v), _ => 0 }).sum::<usize>() + r.as_ref().map(|r| r.count(v)).unwrap_or(0);
            if used == 0 { body.retain(|s| !matches!(s, S::Let(w, ..) if w[0] == v)); ch = true }
        }
    });
    for bl in f.blocks.iter_mut() {
        for s in bl.s.iter_mut() { match s { S::Assign(l, e) => { for k in l.kids_mut() { go(k) } go(e) } S::Expr(e) => go(e), S::Check(a, m) => { go(a); go(m) } _ => {} } }
        if let Some(e) = bl.t.expr_mut() { go(e) }
    }
    ch
}

pub fn arrows(funs: &mut Vec<(String, Out)>) {
    let mut exprs: HashMap<String, (Vec<V>, E, usize)> = HashMap::new();
    for (n, o) in funs.iter() { if let Out::Fun(f) = o { if n.contains("$closure") && f.blocks[0].s.is_empty() { if let T::Return(Some(e)) = &f.blocks[0].t { let mut only = true; e.walk(&mut |x| if let E::Var(v) = x { only &= f.params.contains(v) }); if only && size(e) <= 10 && !e.has_arrow() { exprs.insert(n.clone(), (f.params.clone(), e.clone(), f.vars.len())); } } } } }
    for (_, o) in funs.iter_mut() { if let Out::Fun(f) = o { for _ in 0..3 { if !tidy_arrows(f, &exprs) { break } } } }
    // small straight-line functions
    let mut small: HashMap<String, Func> = HashMap::new();
    for (n, o) in funs.iter() {
        if let Out::Fun(f) = o { if n.contains("$closure") && f.blocks[0].s.len() <= 12 && matches!(f.blocks[0].t, T::Return(_)) && f.vars.iter().all(|v| !v.cell) {
            small.insert(n.clone(), Func { name: f.name.clone(), params: f.params.clone(), vars: f.vars.clone(), blocks: vec![f.blocks[0].clone()], comment: String::new(), is_async: false, fields: f.fields.clone(), tags: f.tags.clone(), big_fields: Default::default() });
        } }
    }
    for (_, o) in funs.iter_mut() {
        let Out::Fun(f) = o else { continue };
        let mut any = false;
        for round in 0..6 {
            let mut done = false;
            let mut vars = std::mem::take(&mut f.vars);
            let mut fields = std::mem::take(&mut f.fields);
            let mut tags = std::mem::take(&mut f.tags);
            let mut go = |e: &mut E| e.walk_mut(&mut |x| {
                let E::Arrow(ps, body, r) = x else { return };
                // the arrow must end in one call to the closure
                let last_is_call = body.is_empty();
                if !last_is_call { return }
                let Some(r0) = r else { return };
                let E::Call(g, args) = &**r0 else { return };
                let E::Glob(name) = &**g else { return };
                let Some(c) = small.get(name) else { return };
                if c.params.len() != args.len() || !args.iter().all(|a| matches!(a, E::Var(_)) || a.is_lit()) { return }
                let base = vars.len();
                vars.extend(c.vars.iter().cloned());
                let map: HashMap<V, E> = c.params.iter().copied().zip(args.iter().cloned()).collect();
                // an argument variable takes the closure's parameter name
                for (p, a) in c.params.iter().zip(args.iter()) { if let E::Var(v) = a { if ps.contains(v) && c.vars[*p].name.is_some() { vars[*v].name = c.vars[*p].name.clone() } } }
                let fix = |e: &mut E| e.walk_mut(&mut |y| match y { E::Var(v) => *y = map.get(v).cloned().unwrap_or(E::Var(base + *v)), E::Arrow(ps, b, _) => { for p in ps.iter_mut() { *p += base } for s in b.iter_mut() { if let S::Let(vs, ..) = s { for v in vs.iter_mut() { *v += base } } } } _ => {} });
                // a parameter that is assigned needs its own variable
                if c.blocks[0].s.iter().any(|s| matches!(s, S::Assign(E::Var(v), _) if c.params.contains(v))) { return }
                let mut seen: Vec<V> = vec![];
                let count = |v: V| c.blocks[0].s.iter().filter(|s| matches!(s, S::Assign(E::Var(w), _) if *w == v)).count();
                let mut out = vec![];
                for s in &c.blocks[0].s {
                    out.push(match s.clone() {
                        S::Assign(E::Var(v), mut e) => { fix(&mut e); if seen.contains(&v) { S::Assign(E::Var(base + v), e) } else { seen.push(v); S::Let(vec![base + v], Some(e), count(v) == 1) } }
                        S::Assign(mut l, mut e) => { fix(&mut l); fix(&mut e); S::Assign(l, e) }
                        S::Expr(mut e) => { fix(&mut e); S::Expr(e) }
                        S::Check(mut a, mut m) => { fix(&mut a); fix(&mut m); S::Check(a, m) }
                        s => s,
                    });
                }
                let res = match &c.blocks[0].t { T::Return(Some(e)) => { let mut e = e.clone(); fix(&mut e); Some(Box::new(e)) } _ => None };
                fields.extend(c.fields.clone()); tags.extend(c.tags.clone());
                *body = out; *r = res;
                done = true;
            });
            for bl in f.blocks.iter_mut() {
                for s in bl.s.iter_mut() { match s { S::Assign(l, e) => { go(l); go(e) } S::Expr(e) => go(e), S::Check(a, m) => { go(a); go(m) } _ => {} } }
                if let Some(e) = bl.t.expr_mut() { go(e) }
            }
            f.vars = vars; f.fields = fields; f.tags = tags;
            let _ = round;
            if !done { break }
            any = true;
            optimize(f);
        }
        if any { optimize(f) }
    }
    for (_, o) in funs.iter_mut() { if let Out::Fun(f) = o { for _ in 0..3 { if !tidy_arrows(f, &exprs) { break } optimize(f) } } }
}

// ---------------------------------------------------------------- late inlining of direct calls

fn stmt_exprs(s: &S) -> Vec<&E> { match s { S::Assign(l, e) => vec![l, e], S::Expr(e) => vec![e], S::Check(c, m) => vec![c, m], S::Let(_, Some(e), _) => vec![e], _ => vec![] } }
fn each_expr(f: &Func, g: &mut dyn FnMut(&E)) { for bl in &f.blocks { for s in &bl.s { for e in stmt_exprs(s) { e.walk(g) } } if let Some(e) = bl.t.expr() { e.walk(g) } } }

/// Replaces calls to library functions that are tiny, or called from one place, with their bodies.
/// `other` counts mentions from outside the functions (vtables, constants).
pub fn calls(funs: &mut Vec<(String, Out)>, keep: &dyn Fn(&str) -> bool, other: &HashMap<String, usize>) {
    // (a library that exports nothing has no functions)
    if funs.is_empty() { return }
    for _round in 0..12 {
        let mut refs: HashMap<String, usize> = other.clone();
        let mut direct: HashMap<String, usize> = HashMap::new();
        let names: std::collections::HashSet<String> = funs.iter().map(|f| f.0.clone()).collect();
        // only count functions that main can still reach
        let mut adj: HashMap<String, Vec<String>> = HashMap::new();
        for (n, o) in funs.iter() { if let Out::Fun(f) = o { let mut v = vec![]; each_expr(f, &mut |e| if let E::Glob(g) = e { if names.contains(g) { v.push(g.clone()) } }); adj.insert(n.clone(), v); } else if let Out::Text(t) = o { adj.insert(n.clone(), crate::module::idents(t).into_iter().filter(|i| names.contains(i)).collect()); } }
        let mut live: std::collections::HashSet<String> = Default::default();
        let mut todo: Vec<String> = vec![funs[0].0.clone()]; todo.extend(other.keys().filter(|k| names.contains(*k)).cloned());
        while let Some(n) = todo.pop() { if live.insert(n.clone()) { todo.extend(adj.get(&n).cloned().unwrap_or_default()) } }
        for (n, o) in funs.iter() {
            if !live.contains(n) { continue }
            match o {
                Out::Fun(f) => each_expr(f, &mut |e| match e { E::Glob(g) => *refs.entry(g.clone()).or_default() += 1, E::Call(g, _) => if let E::Glob(g) = &**g { *direct.entry(g.clone()).or_default() += 1 }, _ => {} }),
                Out::Text(t) => for i in crate::module::idents(t) { *refs.entry(i).or_default() += 2 },
            }
        }
        let mut cand: HashMap<String, Func> = HashMap::new();
        for (n, o) in funs.iter() {
            let Out::Fun(f) = o else { continue };
            if keep(n) || !live.contains(n) || f.blocks.len() > 40 || f.is_async { continue }
            let mut rec = false; each_expr(f, &mut |e| if *e == E::Glob(n.clone()) { rec = true });
            if rec { continue }
            let sz: usize = f.blocks.iter().map(|b| b.s.len() + 1).sum();
            let once = refs.get(n) == Some(&1) && direct.get(n) == Some(&1);
            // blocks the entry can reach (rewrites leave dead ones behind)
            let reach = { let mut r = vec![false; f.blocks.len()]; let mut todo = vec![0]; while let Some(b) = todo.pop() { if !r[b] { r[b] = true; todo.extend(f.blocks[b].t.succ()) } } r };
            let tiny = f.blocks.iter().enumerate().filter(|(i, b)| reach[*i] && (!matches!(b.t, T::Unreachable) || !b.s.is_empty())).count() == 1 && sz <= 40 && { let b = &f.blocks[0]; b.s.len() <= 1 && b.s.iter().chain(std::iter::empty()).map(|s| stmt_exprs(s).iter().map(|e| size(e)).sum::<usize>()).sum::<usize>() + b.t.expr().map(|e| size(e)).unwrap_or(0) <= 14 };
            let few = refs.get(n).is_some_and(|r| *r <= 3) && refs.get(n) == direct.get(n) && sz <= 14;
            if once || tiny || few { cand.insert(n.clone(), copy(f)); }
        }
        if cand.is_empty() { break }
        let mut any = false;
        for (n, o) in funs.iter_mut() {
            if !live.contains(n) { continue }
            let Out::Fun(f) = o else { continue };
            let mut done = 0;
            while done < 60 && f.blocks.len() < 400 && splice(f, n, &cand) { done += 1 }
            if done > 0 { optimize(f); any = true }
        }
        if !any { break }
    }
}
fn copy(f: &Func) -> Func { Func { name: f.name.clone(), params: f.params.clone(), vars: f.vars.clone(), blocks: f.blocks.clone(), comment: String::new(), is_async: false, fields: f.fields.clone(), tags: f.tags.clone(), big_fields: Default::default() } }

fn splice(f: &mut Func, me: &str, cand: &HashMap<String, Func>) -> bool {
    for bi in 0..f.blocks.len() {
        for si in 0..=f.blocks[bi].s.len() {
            // the call must be the first thing with an effect that this statement evaluates
            let target = |e: &E| -> Option<E> { let mut hit = None; find(e, &mut |x| if hit.is_none() { if let E::Call(g, _) = x { if let E::Glob(g) = &**g { if g != me && cand.contains_key(g) { hit = Some(x.clone()) } } } }); hit };
            let is_term = si == f.blocks[bi].s.len();
            let call = if is_term { f.blocks[bi].t.expr().and_then(|e| target(e)) } else { match &f.blocks[bi].s[si] { S::Check(c, _) => target(c), s => stmt_exprs(s).into_iter().rev().find_map(|e| target(e)) } };
            let Some(call) = call else { continue };
            f.vars.push(VarInfo::default());
            let r = f.vars.len() - 1;
            let swap = |e: &mut E| { let mut n = 0; e.walk_mut(&mut |x| if n == 0 && *x == call { *x = E::Var(r); n = 1 }); };
            // check the order on a copy
            let ok = if is_term { let mut t = f.blocks[bi].t.clone(); swap(t.expr_mut().unwrap()); order_ok(t.expr().unwrap(), r) } else {
                let mut s = f.blocks[bi].s[si].clone();
                let mut left = 1; match &mut s { S::Assign(l, e) => { swap(e); if e.count(r) == 0 { swap(l) } } S::Expr(e) => swap(e), S::Check(c, _) => swap(c), _ => left = 0 }
                left == 1 && suses(&s, r) == 1 && stmt_order_ok(&s, r)
            };
            if !ok { f.vars.pop(); continue }
            let E::Call(g, args) = &call else { unreachable!() };
            let E::Glob(g) = &**g else { unreachable!() };
            let c = &cand[g];
            let base = f.vars.len();
            f.vars.extend(c.vars.iter().cloned().map(|mut v| { v.weak = true; v }));
            f.fields.extend(c.fields.clone()); f.tags.extend(c.tags.clone());
            let off = f.blocks.len();
            let tail_block = off + c.blocks.len();
            let fix = |e: &mut E| e.walk_mut(&mut |y| match y { E::Var(v) => *v += base, E::Arrow(ps, b, _) => { for p in ps.iter_mut() { *p += base } for s in b.iter_mut() { if let S::Let(vs, ..) = s { for v in vs.iter_mut() { *v += base } } } } _ => {} });
            let mut new = vec![];
            for b0 in &c.blocks {
                let mut b1 = b0.clone();
                for s in b1.s.iter_mut() { match s { S::Assign(l, e) => { fix(l); fix(e) } S::Expr(e) => fix(e), S::Check(a, m) => { fix(a); fix(m) } S::Let(vs, e, _) => { for v in vs.iter_mut() { *v += base } if let Some(e) = e { fix(e) } } _ => {} } }
                if let Some(e) = b1.t.expr_mut() { fix(e) }
                b1.t.map_succ(&mut |s| s + off);
                if let T::Return(x) = &b1.t { if let Some(e) = x { b1.s.push(S::Assign(E::Var(r), e.clone())) } b1.t = T::Goto(tail_block) }
                new.push(b1);
            }
            let mut tail = Blk { s: f.blocks[bi].s.split_off(si), t: std::mem::replace(&mut f.blocks[bi].t, T::Goto(off)) };
            if is_term { swap(tail.t.expr_mut().unwrap()) } else { match &mut tail.s[0] { S::Assign(l, e) => { swap(e); if e.count(r) == 0 { swap(l) } } S::Expr(e) => swap(e), S::Check(c, _) => swap(c), _ => {} } }
            for (i, p) in c.params.iter().enumerate() { f.blocks[bi].s.push(S::Assign(E::Var(base + p), args.get(i).cloned().unwrap_or(E::Undef))) }
            f.blocks.extend(new);
            f.blocks.push(tail);
            return true;
        }
    }
    false
}
/// Like walk, but not into arrows: their bodies run later.
fn find(e: &E, g: &mut dyn FnMut(&E)) { if matches!(e, E::Arrow(..)) { return } g(e); for k in e.kids() { find(k, g) } }

/// `#[js::async_fn] fn f(a) { return f_body(a) }`: the async body takes the wrapper's name and the wrapper goes,
/// so the output has one `async function f(name, ...)`. Only when nothing else refers to the body.
pub fn merge_async_wrappers(funs: &mut Vec<(String, Out)>) {
    let asyncs: std::collections::HashSet<String> = funs.iter().filter_map(|(n, o)| match o { Out::Fun(f) if f.is_async => Some(n.clone()), _ => None }).collect();
    let mut refs: HashMap<String, usize> = HashMap::new();
    for (_, o) in funs.iter() {
        match o {
            Out::Fun(f) => each_expr(f, &mut |e| if let E::Glob(g) = e { if asyncs.contains(g) { *refs.entry(g.clone()).or_default() += 1 } }),
            Out::Text(t) => for i in crate::module::idents(t) { if asyncs.contains(&i) { *refs.entry(i).or_default() += 2 } },
        }
    }
    let mut pairs: Vec<(String, String)> = vec![]; // (wrapper, body)
    for (n, o) in funs.iter() {
        let Out::Fun(f) = o else { continue };
        // the entry block returns at once, so the other blocks are dead
        if f.is_async || f.blocks.is_empty() { continue }
        let b = &f.blocks[0];
        let call = match (&b.s[..], &b.t) {
            ([], T::Return(Some(c))) => c,
            _ => continue,
        };
        let E::Call(g, a) = call else { continue };
        let E::Glob(g) = &**g else { continue };
        if !asyncs.contains(g) || refs.get(g) != Some(&1) { continue }
        if a.len() != f.params.len() || !a.iter().zip(&f.params).all(|(x, p)| *x == E::Var(*p)) { continue }
        pairs.push((n.clone(), g.clone()));
    }
    for (w, body) in pairs {
        let Some(i) = funs.iter().position(|(n, _)| *n == w) else { continue };
        let Some(j) = funs.iter().position(|(n, _)| *n == body) else { continue };
        if let Out::Fun(f) = &mut funs[j].1 { f.name = w.clone() }
        funs[j].0 = w.clone();
        // the wrapper's place in the list (main comes first) is where the merged function goes
        let merged = funs.remove(j);
        let i = if j < i { i - 1 } else { i };
        funs[i] = merged;
    }
}

/// Calls to library functions that are one small expression of their parameters (`return context;`, a thread-local's
/// accessor; `return self(null).$v;`) replaced by that expression, wherever they are; and calls, as statements, to
/// ones that are one such statement (`self(null).$v = v;`). The arguments must be variables, literals or globals, so
/// nothing is evaluated twice or out of order; no blocks are added, so large functions get them too.
pub fn exprs(funs: &mut Vec<(String, Out)>, keep: &dyn Fn(&str) -> bool) {
    for _ in 0..4 { if !exprs_round(funs, keep) { break } }
}
fn exprs_round(funs: &mut Vec<(String, Out)>, keep: &dyn Fn(&str) -> bool) -> bool {
    let mut ex: HashMap<String, (Vec<V>, E)> = HashMap::new();
    let mut st: HashMap<String, (Vec<V>, S)> = HashMap::new();
    let only_params = |f: &Func, n: &str, e: &E| { let mut only = true; e.walk(&mut |x| match x { E::Var(v) => only &= f.params.contains(v), E::Glob(g) => only &= g != n, _ => {} }); only && size(e) <= 10 && !e.has_arrow() };
    for (n, o) in funs.iter() {
        let Out::Fun(f) = o else { continue };
        if keep(n) || f.is_async || f.blocks.is_empty() { continue }
        match (&f.blocks[0].s[..], &f.blocks[0].t) {
            ([], T::Return(Some(e))) if only_params(f, n, e) => { ex.insert(n.clone(), (f.params.clone(), e.clone())); }
            ([s @ (S::Assign(..) | S::Expr(_))], T::Return(None)) => {
                let ok = match s { S::Assign(l, e) => only_params(f, n, l) && only_params(f, n, e) && !matches!(l, E::Var(_)), S::Expr(e) => only_params(f, n, e), _ => false };
                if ok { st.insert(n.clone(), (f.params.clone(), s.clone())); }
            }
            _ => {}
        }
    }
    if ex.is_empty() && st.is_empty() { return false }
    let pure = |a: &E| matches!(a, E::Var(_) | E::Glob(_)) || a.is_lit();
    // a field read (`el._x`) may move into a body that runs nothing (no calls, no writes): no effect can come between
    fn read(a: &E) -> bool { match a { E::Mem(o, _) => read(o), E::Var(_) | E::Glob(_) => true, a => a.is_lit() } }
    let still = |e: &E| { let mut ok = true; e.walk(&mut |x| if matches!(x, E::Call(..) | E::New(..) | E::Inline(_) | E::Fmt(..) | E::FmtNow(..) | E::FmtArg(..) | E::Arrow(..)) { ok = false }); ok };
    let mut any = false;
    for (_, o) in funs.iter_mut() {
        let Out::Fun(f) = o else { continue };
        let ch = std::cell::Cell::new(false);
        let subst = |ps: &[V], args: &[E], e: &mut E| { let m: HashMap<V, E> = ps.iter().copied().zip(args.iter().cloned()).collect(); e.walk_mut(&mut |q| if let E::Var(v) = q { if let Some(a) = m.get(v) { *q = a.clone() } }) };
        let mut go = |e: &mut E| e.walk_mut(&mut |z| if let E::Call(g, args) = z { if let E::Glob(g) = &**g { if let Some((ps, e)) = ex.get(g) {
            if ps.len() == args.len() && (args.iter().all(|a| pure(a)) || (still(e) && args.iter().all(|a| read(a)))) { let mut e = e.clone(); subst(ps, args, &mut e); *z = e; ch.set(true); }
        } } });
        for bl in f.blocks.iter_mut() {
            for s in bl.s.iter_mut() {
                if let S::Expr(E::Call(g, args)) = s { if let E::Glob(g) = &**g { if let Some((ps, body)) = st.get(g) {
                    if ps.len() == args.len() && args.iter().all(|a| pure(a)) {
                        let args = args.clone();
                        let mut b = body.clone();
                        match &mut b { S::Assign(l, e) => { subst(ps, &args, l); subst(ps, &args, e) } S::Expr(e) => subst(ps, &args, e), _ => {} }
                        *s = b; ch.set(true);
                    }
                } } }
                match s { S::Assign(l, e) => { for k in l.kids_mut() { go(k) } go(e) } S::Expr(e) => go(e), S::Check(a, m) => { go(a); go(m) } S::Let(_, Some(e), _) => go(e), _ => {} }
            }
            if let Some(e) = bl.t.expr_mut() { go(e) }
        }
        if ch.get() { optimize(f); any = true }
    }
    any
}
