//! Control-flow graph -> structured JavaScript (dominator-tree method, Ramsey 2022), tidying, and printing.
use crate::js::*;
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------- structuring
struct St<'a> { f: &'a Func, rpo: Vec<usize>, num: Vec<usize>, kids: Vec<Vec<usize>>, merge: Vec<bool>, header: Vec<bool> }

pub fn structure(f: &Func) -> Result<Vec<S>, String> {
    let n = f.blocks.len();
    let (mut seen, mut post) = (vec![false; n], vec![]);
    let mut st = vec![(0usize, 0usize)];
    seen[0] = true;
    while let Some((x, i)) = st.pop() {
        let s = f.blocks[x].t.succ();
        if i < s.len() { st.push((x, i + 1)); if !std::mem::replace(&mut seen[s[i]], true) { st.push((s[i], 0)) } } else { post.push(x) }
    }
    let rpo: Vec<usize> = post.into_iter().rev().collect();
    let mut num = vec![usize::MAX; n];
    for (i, x) in rpo.iter().enumerate() { num[*x] = i }
    let p = preds(f);
    let idom = idoms(&rpo, &num, &p);
    let dom = |a: usize, mut x: usize| loop { if x == a { return true } if x == 0 { return false } x = idom[x] };
    let (mut merge, mut header, mut kids) = (vec![false; n], vec![false; n], vec![vec![]; n]);
    for &x in &rpo {
        let mut fwd = 0;
        for &q in &p[x] {
            if num[q] >= num[x] { if !dom(x, q) { return Err("irreducible control flow".into()) } header[x] = true } else { fwd += 1 }
        }
        merge[x] = fwd > 1;
        if x != 0 { kids[idom[x]].push(x) }
    }
    let s = St { f, rpo, num, kids, merge, header };
    let mut out = vec![];
    let _ = &s.rpo;
    s.tree(0, &mut out);
    Ok(out)
}
/// Makes an irreducible graph reducible. rustc's coroutines are: an async fn resumes in the middle of the loop it was
/// waiting in. Each loop with more than one entry gets a new header that switches on a variable saying where to go,
/// and every edge into one of its old entries sets that variable and goes to the header; then the same is done inside
/// each loop, without its header. Reducible graphs never come here.
fn reducible(f: &mut Func) {
    let mut seen = vec![false; f.blocks.len()];
    let mut st = vec![0];
    while let Some(x) = st.pop() { if !std::mem::replace(&mut seen[x], true) { st.extend(f.blocks[x].t.succ()) } }
    let all: Vec<usize> = (0..f.blocks.len()).filter(|&x| seen[x]).collect();
    let mut to = None;
    fix_loops(f, &all, &mut to);
}
fn fix_loops(f: &mut Func, set: &[usize], to: &mut Option<V>) {
    for scc in sccs(f, set) {
        let x0 = scc[0];
        if scc.len() == 1 && !f.blocks[x0].t.succ().contains(&x0) { continue }
        let inside: HashSet<usize> = scc.iter().copied().collect();
        let mut p: Vec<Vec<usize>> = vec![vec![]; f.blocks.len()];
        for (b, bl) in f.blocks.iter().enumerate() { for y in bl.t.succ() { p[y].push(b) } }
        let mut entries: Vec<usize> = scc.iter().copied().filter(|&b| b == 0 || p[b].iter().any(|q| !inside.contains(q))).collect();
        entries.sort();
        let mut inner: Vec<usize> = scc.clone();
        let header = if entries.len() == 1 { entries[0] } else {
            // the function's entry cannot be redirected: its contents move to a block of their own
            if entries[0] == 0 {
                let m = f.blocks.len();
                let moved = f.blocks[0].clone();
                f.blocks.push(moved);
                for b in 0..m { f.blocks[b].t.map_succ(&mut |y| if y == 0 { m } else { y }) }
                f.blocks[m].t.map_succ(&mut |y| if y == 0 { m } else { y });
                f.blocks[0] = Blk { s: vec![], t: T::Goto(m) };
                entries[0] = m;
                inner = inner.into_iter().map(|b| if b == 0 { m } else { b }).collect();
            }
            let v = *to.get_or_insert_with(|| { f.vars.push(VarInfo::default()); f.vars.len() - 1 });
            let h = f.blocks.len();
            let last = *entries.last().unwrap();
            let cases = entries[..entries.len() - 1].iter().enumerate().map(|(k, e)| (num(k as u32), *e)).collect();
            f.blocks.push(Blk { s: vec![], t: T::Switch(E::Var(v), cases, Some(last)) });
            let in_loop: HashSet<usize> = inner.iter().copied().collect();
            // one setter per entry and side: those inside the loop belong to it, those outside do not
            let mut setters: HashMap<(usize, bool), usize> = HashMap::new();
            for b in 0..h {
                let from_inside = in_loop.contains(&b);
                let mut t = f.blocks[b].t.clone();
                t.map_succ(&mut |y| match entries.iter().position(|e| *e == y) {
                    Some(k) => *setters.entry((k, from_inside)).or_insert_with(|| { f.blocks.push(Blk { s: vec![S::Assign(E::Var(v), num(k as u32))], t: T::Goto(h) }); f.blocks.len() - 1 }),
                    None => y,
                });
                f.blocks[b].t = t;
            }
            for ((_, from_inside), s) in &setters { if *from_inside { inner.push(*s) } }
            inner.push(h);
            h
        };
        let rest: Vec<usize> = inner.into_iter().filter(|b| *b != header).collect();
        fix_loops(f, &rest, to);
    }
}
/// The strongly connected components of the graph restricted to `set` (Tarjan's algorithm, without recursion).
fn sccs(f: &Func, set: &[usize]) -> Vec<Vec<usize>> {
    let ins: HashSet<usize> = set.iter().copied().collect();
    let (mut index, mut low, mut on) = (HashMap::new(), HashMap::new(), HashSet::new());
    let (mut stack, mut out, mut next) = (vec![], vec![], 0usize);
    for &r in set {
        if index.contains_key(&r) { continue }
        let mut work: Vec<(usize, usize)> = vec![(r, 0)];
        index.insert(r, next); low.insert(r, next); next += 1; stack.push(r); on.insert(r);
        while let Some(&mut (x, ref mut i)) = work.last_mut() {
            let succ: Vec<usize> = f.blocks[x].t.succ().into_iter().filter(|y| ins.contains(y)).collect();
            if *i < succ.len() {
                let y = succ[*i]; *i += 1;
                if !index.contains_key(&y) { index.insert(y, next); low.insert(y, next); next += 1; stack.push(y); on.insert(y); work.push((y, 0)) }
                else if on.contains(&y) { let l = low[&x].min(index[&y]); low.insert(x, l); }
            } else {
                work.pop();
                if let Some(&(p, _)) = work.last() { let l = low[&p].min(low[&x]); low.insert(p, l); }
                if low[&x] == index[&x] {
                    let mut c = vec![];
                    loop { let y = stack.pop().unwrap(); on.remove(&y); c.push(y); if y == x { break } }
                    out.push(c);
                }
            }
        }
    }
    out
}
impl St<'_> {
    fn tree(&self, x: usize, out: &mut Vec<S>) {
        let mut ys: Vec<usize> = self.kids[x].iter().copied().filter(|y| self.merge[*y]).collect();
        ys.sort_by_key(|y| self.num[*y]);
        if self.header[x] { let mut body = vec![]; self.within(x, &ys, &mut body); out.push(S::Loop(x, body)) } else { self.within(x, &ys, out) }
    }
    fn within(&self, x: usize, ys: &[usize], out: &mut Vec<S>) {
        if let Some((y, rest)) = ys.split_last() {
            let mut inner = vec![];
            self.within(x, rest, &mut inner);
            out.push(S::Block(*y, inner));
            self.tree(*y, out);
            return;
        }
        out.extend(self.f.blocks[x].s.iter().cloned());
        match &self.f.blocks[x].t {
            T::Goto(y) => self.branch(x, *y, out),
            T::If(c, y, z) => {
                let (mut a, mut d) = (vec![], vec![]);
                self.branch(x, *y, &mut a); self.branch(x, *z, &mut d);
                out.push(S::If(c.clone(), a, d));
            }
            T::Switch(e, cs, d) => {
                let mut groups: Vec<(Vec<E>, usize)> = vec![];
                for (k, t) in cs { if let Some(g) = groups.iter_mut().find(|g| g.1 == *t) { g.0.push(k.clone()) } else { groups.push((vec![k.clone()], *t)) } }
                let gs = groups.into_iter().map(|(k, t)| { let mut v = vec![]; self.branch(x, t, &mut v); (k, v) }).collect();
                let dd = d.map(|t| { let mut v = vec![]; self.branch(x, t, &mut v); v });
                out.push(S::Switch(e.clone(), gs, dd));
            }
            T::Return(e) => out.push(S::Return(e.clone())),
            T::Unreachable => out.push(S::Unreachable),
        }
    }
    fn branch(&self, x: usize, y: usize, out: &mut Vec<S>) {
        if self.num[y] <= self.num[x] { out.push(S::Continue(y)) }
        // a shared block that only returns a small value: the return itself, rather than a break to it
        else if self.merge[y] && !labels() && self.f.blocks[y].s.is_empty() && matches!(&self.f.blocks[y].t, T::Return(r) if r.as_ref().is_none_or(|e| size(e) <= 3 && !fx(e).writes)) {
            let T::Return(r) = &self.f.blocks[y].t else { unreachable!() };
            out.push(S::Return(r.clone()))
        }
        else if self.merge[y] { out.push(S::Break(y)) } else { self.tree(y, out) }
    }
}

// ---------------------------------------------------------------- tidying
fn lists(s: &S) -> Vec<&Vec<S>> {
    match s {
        S::If(_, a, d) => vec![a, d],
        S::Loop(_, x) | S::While(_, _, x) | S::DoWhile(_, x, _) | S::Block(_, x) | S::ForOf(_, _, _, x) => vec![x],
        S::For(_, _, _, u, x) => vec![u, x],
        S::Switch(_, c, d) => c.iter().map(|x| &x.1).chain(d.iter()).collect(),
        _ => vec![],
    }
}
fn lists_mut(s: &mut S) -> Vec<&mut Vec<S>> {
    match s {
        S::If(_, a, d) => vec![a, d],
        S::Loop(_, x) | S::While(_, _, x) | S::DoWhile(_, x, _) | S::Block(_, x) | S::ForOf(_, _, _, x) => vec![x],
        S::For(_, _, _, u, x) => vec![u, x],
        S::Switch(_, c, d) => c.iter_mut().map(|x| &mut x.1).chain(d.iter_mut()).collect(),
        _ => vec![],
    }
}
fn own_exprs(s: &S) -> Vec<&E> {
    match s {
        S::Assign(l, e) => vec![l, e], S::Expr(e) | S::If(e, ..) | S::While(_, e, _) | S::DoWhile(_, _, e) | S::Switch(e, ..) | S::For(_, _, e, _, _) | S::ForOf(_, _, e, _) => vec![e],
        S::Check(c, m) => vec![c, m], S::Return(Some(e)) => vec![e], S::Let(_, Some(e), _) => vec![e], _ => vec![],
    }
}
fn own_exprs_mut(s: &mut S) -> Vec<&mut E> {
    match s {
        S::Assign(l, e) => vec![l, e], S::Expr(e) | S::If(e, ..) | S::While(_, e, _) | S::DoWhile(_, _, e) | S::Switch(e, ..) | S::For(_, _, e, _, _) | S::ForOf(_, _, e, _) => vec![e],
        S::Check(c, m) => vec![c, m], S::Return(Some(e)) => vec![e], S::Let(_, Some(e), _) => vec![e], _ => vec![],
    }
}
fn any(s: &[S], f: &mut dyn FnMut(&S) -> bool) -> bool { s.iter().any(|x| f(x) || lists(x).into_iter().any(|l| any(l, f))) }
fn targets(s: &[S], l: usize) -> (bool, bool) { (any(s, &mut |x| *x == S::Break(l)), any(s, &mut |x| *x == S::Continue(l))) }
/// Control never reaches the end of the list.
fn ends(s: &[S]) -> bool {
    match s.last() {
        Some(S::Break(_) | S::Continue(_) | S::Return(_) | S::Unreachable) => true,
        Some(S::If(_, a, d)) => ends(a) && ends(d),
        Some(S::Block(l, x)) => ends(x) && !targets(x, *l).0,
        Some(S::Loop(l, x)) => !targets(x, *l).0,
        Some(S::Switch(_, c, Some(d))) => c.iter().all(|x| ends(&x.1)) && ends(d),
        Some(S::Expr(E::Call(f, _))) => matches!(&**f, E::Glob(g) if g.starts_with("$panic")),
        _ => false,
    }
}
/// Removes jumps that go where control would go anyway. `fall` = the jump that falling off the end is equal to.
fn drop_tail(v: &mut Vec<S>, fall: &[S]) -> bool {
    let mut ch = false;
    if let Some(l) = v.last() { if fall.contains(l) { v.pop(); ch = true } }
    // if (c) { a; break L } rest, where what comes after the list is `break L`:  if (c) { a } else { rest }. Also when
    // `a` never ends normally but breaks to L inside: as the else's other arm, it is last, and those breaks can go.
    let to_fall = |j: &S| matches!(j, S::Break(_)) && fall.contains(j);
    // (only when that removes them all: tidy puts an `a` that ends back before `rest`)
    let leaves = |s: &S| matches!(s, S::If(_, a, d) if d.is_empty() && (a.last().is_some_and(to_fall) || ends(a) && any(a, &mut |x| to_fall(x)) && { let mut t = a.clone(); drop_tail(&mut t, fall); !any(&t, &mut |x| to_fall(x)) }));
    if !labels() { if let Some(i) = (0..v.len().saturating_sub(1)).find(|&i| leaves(&v[i])) {
        let rest: Vec<S> = v.drain(i + 1..).collect();
        if let S::If(_, a, d) = &mut v[i] { if a.last().is_some_and(to_fall) { a.pop(); } *d = rest }
        ch = true;
    } }
    match v.last_mut() {
        Some(S::If(_, a, d)) => { ch |= drop_tail(a, fall); ch |= drop_tail(d, fall) }
        Some(S::Block(l, x)) => { let mut f2 = fall.to_vec(); f2.push(S::Break(*l)); ch |= drop_tail(x, &f2) }
        Some(S::Switch(_, c, d)) => { for x in c { ch |= drop_tail(&mut x.1, fall) } if let Some(d) = d { ch |= drop_tail(d, fall) } }
        // a loop last in the list: leaving it goes where `break L` would, so `break L` inside it can be its own break
        Some(S::Loop(l, x) | S::While(l, _, x)) if !labels() => { let l = *l; for j in fall { if let S::Break(k) = j { ch |= retarget(x, *k, l) } } }
        _ => {}
    }
    ch
}
fn retarget(v: &mut [S], from: usize, to: usize) -> bool {
    let mut ch = false;
    for s in v.iter_mut() {
        if *s == S::Break(from) { *s = S::Break(to); ch = true }
        for l in lists_mut(s) { ch |= retarget(l, from, to) }
    }
    ch
}

fn tidy(v: &mut Vec<S>, changed: &mut bool) {
    for s in v.iter_mut() {
        for l in lists_mut(s) { tidy(l, changed) }
        match s {
            S::Block(l, x) => { let l = *l; *changed |= drop_tail(x, &[S::Break(l)]) }
            S::Loop(l, x) | S::While(l, _, x) => {
                let l = *l; *changed |= drop_tail(x, &[S::Continue(l)]);
                tail_else(x, l, changed);
            }
            _ => {}
        }
    }
    let mut out: Vec<S> = vec![];
    let mut it = std::mem::take(v).into_iter().peekable();
    while let Some(s) = it.next() {
        match s {
            S::Block(l, x) if !targets(&x, l).0 => { out.extend(x); *changed = true }
            // if (c) { ...; break L }  with L = the block: rest of block becomes else
            S::Block(l, mut x) => {
                let n = x.len();
                let mut done = false;
                for i in 0..n.saturating_sub(1) {
                    if let S::If(_, a, d) = &x[i] {
                        if d.is_empty() && a.last() == Some(&S::Break(l)) {
                            let rest: Vec<S> = x.drain(i + 1..).collect();
                            if let S::If(_, a, d) = &mut x[i] { a.pop(); *d = rest }
                            done = true; break;
                        }
                    }
                }
                if done { *changed = true }
                out.push(S::Block(l, x));
            }
            S::If(c, a, d) if a.is_empty() && d.is_empty() => { if fx(&c).writes { out.push(S::Expr(c)) } *changed = true }
            S::If(c, a, d) if a.is_empty() => { out.push(S::If(not(c), d, vec![])); *changed = true }
            // if (c) { a; exit } else { d }  ->  if (c) { a; exit } d
            S::If(c, a, d) if ends(&a) && !d.is_empty() && !(ends(&d) && weight(&d) < weight(&a)) => { out.push(S::If(c, a, vec![])); out.extend(d); *changed = true }
            S::If(c, a, d) if ends(&d) && !d.is_empty() => { out.push(S::If(not(c), d, vec![])); out.extend(a); *changed = true }
            // x = value chosen by an if
            S::If(c, a, d) => match (a.as_slice(), d.as_slice()) {
                ([S::Assign(E::Var(x), e1)], [S::Assign(E::Var(y), e2)]) if x == y && size(e1) + size(e2) < 16 && !matches!(e1, E::Cond(..)) => {
                    let mut e = E::Cond(b(c.clone()), b(e1.clone()), b(e2.clone())); simp_all(&mut e);
                    out.push(S::Assign(E::Var(*x), e)); *changed = true
                }
                _ => out.push(S::If(c, a, d)),
            },
            S::Loop(l, mut x) => {
                // if (c) { a; continue } rest-that-leaves  ->  if (!c) { rest } a
                for i in 0..x.len() {
                    match &x[i] {
                        S::If(c, a, d) if d.is_empty() && i + 1 < x.len() && (a.last() == Some(&S::Continue(l))) && ends(&x[i + 1..]) && !targets(&x[i + 1..], l).1 => {
                            let rest: Vec<S> = x.drain(i + 1..).collect();
                            let Some(S::If(c, mut a, _)) = x.pop() else { unreachable!() };
                            a.pop();
                            x.push(S::If(not(c), rest, vec![]));
                            x.extend(a);
                            *changed = true;
                            break;
                        }
                        S::Assign(..) | S::Check(..) | S::Expr(_) => {}
                        _ => break,
                    }
                }
                // move the code that leaves the loop after it
                if !targets(&x, l).0 {
                    for i in 0..x.len() {
                        let S::If(_, a, _) = &x[i] else { continue };
                        // an `if` whose body leaves the loop without continuing it
                        if ends(a) && !targets(a, l).1 && !matches!(a.as_slice(), [S::Unreachable]) && !(a.len() == 1 && i > 0 && matches!(a[0], S::Return(_)) && !iter_head(&x[..i])) {
                            let is_first = i == 0 || x[..i].iter().all(|s| matches!(s, S::Assign(..) | S::Check(..) | S::Expr(_)));
                            if !is_first { break }
                            if let S::If(_, a, _) = &mut x[i] {
                                let after = std::mem::replace(a, vec![S::Break(l)]);
                                out.push(S::Loop(l, x));
                                out.extend(after);
                                *changed = true;
                                x = vec![];
                                break;
                            }
                        }
                    }
                    if x.is_empty() { continue }
                }
                // while (c) and do/while
                if let Some(S::If(c, a, d)) = x.first() {
                    if a.as_slice() == [S::Break(l)] && d.is_empty() {
                        let c = not(c.clone()); x.remove(0);
                        out.push(S::While(l, c, x)); *changed = true; continue;
                    }
                }
                if let Some(S::If(c, a, d)) = x.last() {
                    if a.as_slice() == [S::Break(l)] && d.is_empty() && !targets(&x, l).1 {
                        let c = not(c.clone()); x.pop();
                        out.push(S::DoWhile(l, x, c)); *changed = true; continue;
                    }
                }
                out.push(S::Loop(l, x));
            }
            s => { let stop = ends(std::slice::from_ref(&s)); out.push(s); if stop && it.peek().is_some() { *changed = true; break } }
        }
    }
    *v = out;
}
/// `if (c) { a; continue } rest` at the end of a loop body  ->  `if (c) { a } else { rest }`
fn tail_else(x: &mut Vec<S>, l: usize, changed: &mut bool) {
    for i in 0..x.len().saturating_sub(1) {
        let hit = matches!(&x[i], S::If(_, a, d) if d.is_empty() && a.len() > 1 && a.last() == Some(&S::Continue(l))) && !ends(&x[i + 1..]) && weight(&x[i + 1..]) <= 12;
        if hit { let rest: Vec<S> = x.drain(i + 1..).collect(); if let S::If(_, a, d) = &mut x[i] { a.pop(); *d = rest } *changed = true; break }
    }
    if let Some(S::If(_, a, d)) = x.last_mut() { tail_else(a, l, changed); tail_else(d, l, changed) }
}
fn iter_head(s: &[S]) -> bool { matches!(s, [S::Assign(E::Var(_), E::Call(g, _))] if matches!(&**g, E::Mem(_, m) if m == "next")) }
fn weight(s: &[S]) -> usize { s.iter().map(|x| 1 + lists(x).into_iter().map(|l| weight(l)).sum::<usize>()).sum() }

/// while (i < n) { ...; i = i + 1 }  ->  for (...)
fn take_init(v: &mut Vec<S>, i: &mut usize, x: V) -> Option<Box<S>> {
    // the initial value may sit a few statements earlier
    let mut k = *i;
    while k > 0 && *i - k < 4 {
        k -= 1;
        match &v[k] {
            S::Assign(E::Var(y), e) if *y == x => { if size(e) <= 6 && !fx(e).writes && !(k + 1..*i).any(|j| sfx(&v[j]).writes && fx(e).reads || { let mut h = false; e.walk(&mut |q| if let E::Var(w) = q { if ndefs(&v[j], *w) > 0 { h = true } }); h }) { let s = v.remove(k); *i -= 1; return Some(Box::new(s)) } return None }
            s if refs(s, x) || !matches!(s, S::Assign(E::Var(_), _)) => return None,
            _ => {}
        }
    }
    None
}
fn rename_e(e: &mut E, a: V, c: V) { e.walk_mut(&mut |x| if *x == E::Var(a) { *x = E::Var(c) }) }
fn rename_s(s: &mut S, a: V, c: V) {
    if let S::For(_, Some(i), ..) = s { rename_s(i, a, c) }
    for e in own_exprs_mut(s) { rename_e(e, a, c) }
    for l in lists_mut(s) { for s in l { rename_s(s, a, c) } }
}
/// Is `x` mentioned anywhere except inside loop `l` and one plain initialization?
fn outside_uses(all: &[S], x: V, l: usize) -> bool {
    fn go(v: &[S], x: V, l: usize, n: &mut usize) {
        for s in v {
            if matches!(s, S::While(k, ..) | S::Loop(k, _) if *k == l) { continue }
            for e in own_exprs(s) { *n += e.count(x) }
            if let S::For(_, Some(i), ..) = s { go(std::slice::from_ref(i), x, l, n) }
            for y in lists(s) { go(y, x, l, n) }
        }
    }
    let mut n = 0; go(all, x, l, &mut n); n > 1
}
fn fors(v: &mut Vec<S>, v_all: &[S], renames: &mut Vec<(V, V)>) {
    for s in v.iter_mut() { for l in lists_mut(s) { fors(l, v_all, renames) } }
    let mut i = 0;
    while i < v.len() {
        if let S::While(l, c, body) = &v[i] {
            let (l, mut c, mut body) = (*l, c.clone(), body.clone());
            // put the loop variable on the left of the comparison
            if let E::Bin(op, x, y) = &c {
                let assigned = |e: &E| matches!(e, E::Var(v) if body.iter().any(|s| ndefs(s, *v) > 0));
                if assigned(y) && !assigned(x) { let f = match *op { "<" => ">", ">" => "<", "<=" => ">=", ">=" => "<=", "<f" => ">f", ">f" => "<f", "<=f" => ">=f", ">=f" => "<=f", o => o }; c = E::Bin(f, y.clone(), x.clone()) }
            }
            // `i = s` at the top with `s = s + 1` right after it: use one variable
            let at = body.iter().take(3).position(|s| matches!(s, S::Assign(E::Var(_), E::Var(s)) if c.count(*s) > 0));
            if let Some(k) = at {
                if let (S::Assign(E::Var(iv), E::Var(sv)), Some(S::Assign(E::Var(s2), step))) = (body[k].clone(), body.get(k + 1).cloned()) {
                    let plain = matches!(&step, E::Bin("+", a, n) if (**a == E::Var(sv) || **a == E::Var(iv)) && matches!(**n, E::Num(_))) ;
                    let rest_ok = !body[k + 2..].iter().any(|s| refs(s, sv) || ndefs(s, iv) > 0) && !body[..k].iter().any(|s| refs(s, iv) || ndefs(s, sv) > 0);
                    if s2 == sv && plain && rest_ok && !outside_uses(v_all, sv, l) {
                        let mut st = step.clone(); rename_e(&mut st, iv, sv);
                        body.drain(k..k + 2);
                        for s in body.iter_mut() { rename_s(s, iv, sv) }
                        renames.push((sv, iv));
                        body.push(S::Assign(E::Var(sv), st));
                        // `continue` must still run the step: only as a for loop
                        let step = body.pop().unwrap();
                        let init = take_init(v, &mut i, sv);
                        v[i] = S::For(l, init, c, vec![step], body);
                        i += 1; continue;
                    }
                }
            }
            v[i] = S::While(l, c, body);
        }
        if let S::While(l, c, body) = &v[i] {
            let l = *l;
            if let Some(S::Assign(E::Var(x), e)) = body.last() {
                let x = *x;
                if c.count(x) > 0 && e.count(x) > 0 && size(e) <= 7 && !targets(body, l).1 && !any(&body[..body.len() - 1], &mut |s| matches!(s, S::Assign(E::Var(y), _) if *y == x)) {
                    let mut body = body.clone(); let c = c.clone();
                    let step = body.pop().unwrap();
                    let init = take_init(v, &mut i, x);
                    v[i] = S::For(l, init, c, vec![step], body);
                }
            }
        }
        i += 1;
    }
}

/// An array literal that is only looped over does not need a typed array or a slice around it.
fn plain_source(e: &E) -> E {
    if let E::New(c, a) = e { if c == "Slice" && a.len() == 3 && a[1] == E::Num(0.0) { match &a[0] {
        E::Call(g, items) if matches!(&**g, E::Mem(t, m) if m == "of" && matches!(&**t, E::Glob(n) if n.ends_with("Array"))) && items.len() <= 64 => return E::Arr(items.clone()),
        E::Arr(_) => return a[0].clone(),
        _ => {}
    } } }
    e.clone()
}
/// it = xs.iter(); for (;;) { x = it.next(); if (x === null) break; ... }  ->  for (const x of xs) { ... }
fn forofs(v: &mut Vec<S>) {
    for s in v.iter_mut() { for l in lists_mut(s) { forofs(l) } }
    let mut i = 0;
    while i < v.len() {
        let mut new = None;
        if let S::Loop(l, body) = &v[i] {
            if let [S::Assign(E::Var(x), E::Call(g, a)), S::If(E::Bin("===", p, q), br, els), rest @ ..] = body.as_slice() {
                if let E::Mem(it, m) = &**g { if let E::Var(it) = **it {
                    if m == "next" && a.is_empty() && **p == E::Var(*x) && **q == E::Null && br.as_slice() == [S::Break(*l)] && els.is_empty()
                        && !rest.iter().any(|s| refs(s, it) || ndefs(s, *x) > 0) && !v[i + 1..].iter().any(|s| refs(s, *x) || refs(s, it)) {
                        if let Some(k) = (0..i).rev().find(|k| refs(&v[*k], it)) {
                            if let S::Assign(E::Var(y), E::Call(g2, a2)) = &v[k] { if let E::Mem(src, m2) = &**g2 { if *y == it && m2 == "iter" && a2.is_empty() && i - k <= 4 && (i == k + 1 || !fx(src).writes) {
                                new = Some((k, S::ForOf(*l, *x, plain_source(src), rest.to_vec())));
                            } } }
                        }
                    }
                } }
            }
        }
        if let Some((k, s)) = new { v[i] = s; v.remove(k); continue }
        i += 1;
    }
}

// ---------------------------------------------------------------- declarations
fn refs(s: &S, x: V) -> bool { own_exprs(s).iter().any(|e| e.count(x) > 0) || matches!(s, S::For(_, Some(i), ..) if refs(i, x)) || lists(s).into_iter().any(|l| l.iter().any(|s| refs(s, x))) }
fn ndefs(s: &S, x: V) -> usize {
    (matches!(s, S::Assign(E::Var(y), _) if *y == x) as usize) + (matches!(s, S::For(_, Some(i), ..) if ndefs(i, x) > 0) as usize) + lists(s).into_iter().flatten().map(|s| ndefs(s, x)).sum::<usize>()
}
fn bound_by_forof(v: &[S], x: V) -> bool { any(v, &mut |s| matches!(s, S::ForOf(_, y, ..) if *y == x)) }
fn place(v: &mut Vec<S>, x: V, total: usize, live: &dyn Fn(usize, V) -> bool) {
    let hits: Vec<usize> = (0..v.len()).filter(|i| refs(&v[*i], x)).collect();
    if hits.is_empty() { return }
    let first = hits[0];
    if hits.len() == 1 {
        // go deeper if everything is inside one nested list
        let carried = match &v[first] { S::Loop(l, _) | S::While(l, ..) | S::DoWhile(l, ..) | S::For(l, ..) | S::ForOf(l, ..) => live(*l, x), _ => false };
        let own = own_exprs(&v[first]).iter().any(|e| e.count(x) > 0);
        if let S::For(_, Some(i), ..) = &mut v[first] {
            if let S::Assign(E::Var(y), e) = &**i { if *y == x { **i = S::Let(vec![x], Some(e.clone()), false); return } }
        }
        if !carried && !own {
            let mut ls = lists_mut(&mut v[first]);
            let inside: Vec<usize> = (0..ls.len()).filter(|i| ls[*i].iter().any(|s| refs(s, x))).collect();
            if inside.len() == 1 { place(ls[inside[0]], x, total, live); return }
        }
    }
    if let S::Assign(E::Var(y), e) = &v[first] {
        if *y == x && e.count(x) == 0 { v[first] = S::Let(vec![x], Some(e.clone()), total == 1); return }
    }
    if let Some(S::Let(xs, None, _)) = (first > 0).then(|| &mut v[first - 1]) { xs.push(x) } else { v.insert(first, S::Let(vec![x], None, false)) }
}

// ---------------------------------------------------------------- printing
pub fn escape(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c { '"' => o += "\\\"", '\\' => o += "\\\\", '\n' => o += "\\n", '\r' => o += "\\r", '\t' => o += "\\t", '\0' => o += "\\x00",
            c if (c as u32) < 32 || c == '\u{2028}' || c == '\u{2029}' || c == '\u{feff}' => o += &format!("\\u{:04x}", c as u32), c => o.push(c) }
    }
    o + "\""
}
/// identifiers a JS snippet declares: `const|let|var x`, arrow parameters (`x =>`, `(a, b) =>`)
fn snippet_locals(t: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let toks = js_tokens(t);
    for (i, tk) in toks.iter().enumerate() {
        if matches!(tk.as_str(), "const" | "let" | "var") { if let Some(n) = toks.get(i + 1) { if is_ident(n) { out.push(n.clone()) } } }
        if tk == "=>" && i > 0 {
            if is_ident(&toks[i - 1]) { out.push(toks[i - 1].clone()) }
            else if toks[i - 1] == ")" { let mut j = i - 1; while j > 0 && toks[j] != "(" { j -= 1; if is_ident(&toks[j]) { out.push(toks[j].clone()) } } }
        }
    }
    out.sort(); out.dedup(); out
}
fn is_ident(s: &str) -> bool { s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$') && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') && !matches!(s, "true" | "false" | "null" | "undefined" | "this" | "new" | "typeof" | "return") }
/// identifiers and punctuation, strings skipped
fn js_tokens(t: &str) -> Vec<String> {
    let mut out = vec![]; let cs: Vec<char> = t.chars().collect(); let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '"' || c == '\'' || c == '`' { let q = c; i += 1; while i < cs.len() && cs[i] != q { if cs[i] == '\\' { i += 1 } i += 1 } i += 1; continue }
        if c.is_alphanumeric() || c == '_' || c == '$' { let st = i; while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == '$') { i += 1 } out.push(cs[st..i].iter().collect()); continue }
        if c == '=' && cs.get(i + 1) == Some(&'>') { out.push("=>".into()); i += 2; continue }
        if !c.is_whitespace() { out.push(c.to_string()) }
        i += 1;
    }
    out
}
/// whether `t` uses `name` as an identifier (not as a property after `.`)
fn has_ident(t: &str, name: &str) -> bool { rename_idents(t, &[name.to_string()]) != t }
/// renames identifiers (outside strings, not after `.`, not object keys `x:`) to `name$s`
fn rename_idents(t: &str, names: &[String]) -> String {
    let cs: Vec<char> = t.chars().collect(); let mut o = String::new(); let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '"' || c == '\'' || c == '`' { let q = c; let st = i; i += 1; while i < cs.len() && cs[i] != q { if cs[i] == '\\' { i += 1 } i += 1 } i = (i + 1).min(cs.len()); o.extend(&cs[st..i]); continue }
        if c.is_alphabetic() || c == '_' || c == '$' {
            let st = i; while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == '$') { i += 1 }
            let w: String = cs[st..i].iter().collect();
            let prev = cs[..st].iter().rev().find(|c| !c.is_whitespace());
            let next = cs[i..].iter().find(|c| !c.is_whitespace());
            let is_key = next == Some(&':') && matches!(prev, Some('{') | Some(','));
            if names.contains(&w) && prev != Some(&'.') && !is_key { o += &w; o += "$s" } else { o += &w }
            continue
        }
        if c.is_ascii_digit() { while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '.') { o.push(cs[i]); i += 1 } continue }
        o.push(c); i += 1;
    }
    o
}
fn number(n: f64) -> String {
    if n.is_nan() { "NaN".into() } else if n.is_infinite() { if n > 0.0 { "Infinity".into() } else { "-Infinity".into() } }
    else if n == 0.0 && n.is_sign_negative() { "-0".into() } else if n.fract() == 0.0 && n.abs() < 1e21 { format!("{}", n as i128) } else if n.abs() >= 1e21 || n.abs() < 1e-6 { format!("{n:e}") } else { format!("{n}") }
}
fn prec(e: &E) -> u8 {
    match e {
        E::Cond(..) => 3,
        E::Arrow(..) => 2,
        // JS text from an import (`typeof X === "function" && $0 instanceof X`): could be anything, so in parentheses
        // wherever an operator applies to it
        E::Inline(_) => 2,
        E::Bin(op, ..) => match *op { "||" | "??" => 4, "&&" => 5, "|" => 6, "^" => 7, "&" => 8, "===" | "!==" => 9, "<" | ">" | "<=" | ">=" | "<f" | ">f" | "<=f" | ">=f" | "instanceof" => 10, "<<" | ">>" | ">>>" => 11, "+" | "-" => 12, "*" | "/" | "%" => 13, _ => 1 },
        E::Un(..) => 15,
        e if is_await(e) => 15,
        E::Num(n) if *n < 0.0 || (*n == 0.0 && n.is_sign_negative()) => 15,
        E::Big(s) if s.starts_with('-') => 15,
        E::FmtNow(FmtKind::Plain, x) => prec(x),
        E::New(..) | E::Call(..) | E::Mem(..) | E::Idx(..) => 18,
        _ => 20,
    }
}
pub struct Pr<'a> { pub names: &'a dyn Fn(V) -> String, pub cell: &'a dyn Fn(V) -> bool }
impl Pr<'_> {
    fn p(&self, e: &E, min: u8) -> String { let s = self.e(e); if prec(e) < min { format!("({s})") } else { s } }
    /// A template's text, between backticks (also the tagged `$f` one)
    fn backticks(&self, ps: &[Part]) -> String {
        let mut o = String::from("`");
        for p in ps {
            match p { Part::Lit(l) => for c in l.chars() { match c { '`' => o += "\\`", '\\' => o += "\\\\", '$' => o += "\\$", '\r' => o += "\\r", '\n' => o += "\\n", '\0' => o += "\\x00", c => o.push(c) } }, Part::Ex(x) => o += &format!("${{{}}}", self.e(x)) }
        }
        o + "`"
    }
    fn args(&self, a: &[E]) -> String { a.iter().map(|x| self.p(x, 2)).collect::<Vec<_>>().join(", ") }
    pub fn e(&self, e: &E) -> String {
        match e {
            E::Num(n) => number(*n), E::Tag(n, s) => if s.is_empty() { number(*n) } else { format!("{} /* {s} */", number(*n)) }, E::Big(s) => format!("{s}n"), E::Str(s) => escape(s), E::Bool(v) => v.to_string(), E::Null => "null".into(), E::Undef => "undefined".into(),
            E::Var(v) => (self.names)(*v), E::Glob(g) => g.clone(),
            E::Mem(o, f) => format!("{}.{f}", if matches!(**o, E::Num(_)) { format!("({})", self.e(o)) } else { self.p(o, 18) }),
            E::Idx(o, i) => format!("{}[{}]", self.p(o, 18), self.e(i)),
            E::Call(f, a) if **f == glob("$postinc") => format!("{}++", self.p(&a[0], 18)),
            E::Call(f, a) if **f == glob("$await") => format!("await {}", self.p(&a[0], 15)),
            // the try around formatting (shims.rs, Arguments::new) runs its argument inside: `$fmtTry(() => x)`
            // (formatting that may fail, as a template: tagged `$f`, which stops at a Display's Err, rt.js)
            E::Call(f, a) if **f == E::Glob("$fmtTry".into()) && a.len() == 1 && matches!(a[0], E::Tmpl(_)) => { let E::Tmpl(ps) = &a[0] else { unreachable!() }; format!("$f{}", self.backticks(ps)) }
            E::Call(f, a) if **f == E::Glob("$fmtTry".into()) && a.len() == 1 => format!("$fmtTry(() => {})", self.p(&a[0], 2)),
            E::Call(f, a) => format!("{}({})", self.p(f, 18), self.args(a)),
            E::New(c, a) => format!("new {c}({})", self.args(a)),
            E::Bin(op, x, y) => {
                let pr = prec(e);
                // JS needs parentheses when mixing bit operators with comparisons; keep them for readers too
                let l = match &**x { E::Bin(o2, ..) if matches!(*op, "|" | "&" | "^") && *o2 != *op && matches!(*o2, "|" | "&" | "^" | "<<" | ">>" | ">>>") => format!("({})", self.e(x)), _ => self.p(x, pr) };
                let r = self.p(y, pr + 1);
                let r = if (*op == "-" && r.starts_with('-')) || (*op == "+" && r.starts_with('+')) { format!("({r})") } else { r };
                format!("{l} {} {r}", if *op == "instanceof" { op } else { op.trim_end_matches('f') })
            }
            E::Un(op, x) => { let s = self.p(x, 15); if op.len() > 1 { format!("{op} {s}") } else if *op == "-" && s.starts_with('-') { format!("-({s})") } else { format!("{op}{s}") } }
            E::Cond(c, x, y) => format!("{} ? {} : {}", self.p(c, 4), self.p(x, 2), self.p(y, 2)),
            E::Arr(a) => format!("[{}]", self.args(a)),
            E::Obj(f) => if f.is_empty() { "{}".into() } else { format!("{{ {} }}", f.iter().map(|(k, v)| { let s = self.p(v, 2); if s == *k { s } else { format!("{k}: {s}") } }).collect::<Vec<_>>().join(", ")) },
            E::Ref(x) => match &**x {
                E::Mem(o, f) => format!("new FieldRef({}, {})", self.p(o, 2), escape(f)),
                E::Idx(o, i) => format!("new Elem({}, {})", self.p(o, 2), self.p(i, 2)),
                E::Var(v) if (self.cell)(*v) => (self.names)(*v),
                x => format!("new Cell({})", self.p(x, 2)),
            },
            E::Tmpl(ps) => {
                if let [Part::Ex(x)] = ps.as_slice() { return match x { E::FmtNow(FmtKind::Plain, x) => format!("String({})", self.p(x, 2)), x => self.p(x, 2) } }
                if ps.iter().all(|p| matches!(p, Part::Lit(_))) { return escape(&ps.iter().map(|p| match p { Part::Lit(l) => l.as_str(), _ => "" }).collect::<String>()) }
                self.backticks(ps)
            }
            E::Fmt(ps, a) => {
                let ps: Vec<String> = ps.iter().map(|p| match p { Piece::Lit(l) => escape(l), Piece::Arg { index, spec } => match spec { None => index.to_string(),
                    // a width or precision taken from an argument (`{:1$}`, `{:.*}`): `"@k"`, which $args reads from it
                    Some(s) => format!("[{index}, {}]", s.split(", ").map(|x| if x.starts_with('@') { escape(x) } else { x.to_string() }).collect::<Vec<_>>().join(", ")) } }).collect();
                format!("$args([{}], {})", ps.join(", "), self.p(a, 2))
            }
            E::Inline(ps) => {
                // A name the snippet declares (`const v = ..`, an arrow's parameter) that an argument also prints as
                // would capture the argument: rename the snippet's own in its text (only then).
                let printed: Vec<Option<String>> = ps.iter().map(|p| match p { Part::Ex(e) => Some(self.p(e, 2)), _ => None }).collect();
                let lits: String = ps.iter().filter_map(|p| if let Part::Lit(l) = p { Some(l.as_str()) } else { None }).collect::<Vec<_>>().join(" ");
                let clash: Vec<String> = snippet_locals(&lits).into_iter().filter(|d| printed.iter().flatten().any(|t| has_ident(t, d))).collect();
                let mut o = String::new();
                let mut skip = 0;
                for (i, p) in ps.iter().enumerate() {
                    match p {
                        Part::Lit(l) => { let l = &l[std::mem::take(&mut skip)..]; o += &if clash.is_empty() { l.to_string() } else { rename_idents(l, &clash) } }
                        Part::Ex(e) => {
                            let next = match ps.get(i + 1) { Some(Part::Lit(l)) => l.as_str(), _ => "" };
                            // (() => x)()  is just  x
                            if let (E::Arrow(a, b, Some(r)), true) = (e, next.starts_with("()")) { if a.is_empty() && b.is_empty() { skip = 2; o += &self.p(r, if o.ends_with("return ") { 2 } else { 18 }); continue } }
                            let alone = (o.is_empty() || o.ends_with(['(', ',', ' ', ':', '['])) && !o.ends_with("return ") && next.trim_start().starts_with([')', ',', '}', ']']);
                            // after `new`, a call must be in parentheses (`new (f(x))(y)`, not `new f(x)(y)`)
                            let after_new = o.trim_end().ends_with("new") && o.trim_end().strip_suffix("new").is_some_and(|b| !b.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$'));
                            o += &self.p(e, if after_new { 19 } else if alone { 2 } else { 18 });
                        }
                    }
                }
                o
            }
            E::Arrow(ps, body, r) => {
                let args = match ps.as_slice() { [p] => (self.names)(*p), ps => format!("({})", ps.iter().map(|p| (self.names)(*p)).collect::<Vec<_>>().join(", ")) };
                let args = if ps.len() == 1 { format!("({args})") } else { args };
                if body.is_empty() { return match r { Some(e) => { let t = self.p(e, 2); if t.starts_with('{') { format!("{args} => ({t})") } else { format!("{args} => {t}") } } None => format!("{args} => {{}}") } }
                let mut t = String::new();
                self.body(body, 1, &mut t, &mut vec![]);
                let one = body.len() == 1 && r.is_none() && t.lines().count() == 1;
                if one && matches!(body[0], S::Expr(_)) { let x = t.trim().trim_end_matches(';'); return if x.starts_with('{') { format!("{args} => ({x})") } else { format!("{args} => {x}") } }
                if let Some(e) = r { t += &format!("  return {};\n", self.e(e)) }
                format!("{args} => {{\n{t}}}")
            }
            E::FmtArg(_, v, f) => format!("{{ v: {}, f: {} }}", self.p(v, 2), self.p(f, 2)),
            E::FmtNow(k, x) => match k { FmtKind::Plain => self.e(x), FmtKind::Str => format!("$str({})", self.p(x, 2)), FmtKind::Char => format!("$char({})", self.p(x, 2)), FmtKind::F64 => format!("$fl({})", self.p(x, 2)), FmtKind::F32 => format!("$f32s({})", self.p(x, 2)) },
        }
    }
    fn assign(&self, l: &E, e: &E) -> String {
        let ls = self.e(l);
        // x = x + y  ->  x += y
        if let E::Bin(op @ ("+" | "-" | "*" | "/"), x, y) = e { if **x == *l && fx(l).writes == false {
            return if **y == E::Num(1.0) && matches!(*op, "+" | "-") { format!("{ls}{op}{op}") } else { format!("{ls} {op}= {}", self.p(y, 2)) };
        } }
        format!("{ls} = {}", self.p(e, 2))
    }
    pub fn body(&self, v: &[S], ind: usize, o: &mut String, loops: &mut Vec<(usize, bool)>) {
        let mut t = String::new();
        for s in v { let a = t.len(); self.stmts(std::slice::from_ref(s), ind, &mut t, loops); if own_exprs(s).iter().any(|e| e.has_arrow()) && lists(s).is_empty() { let x = t.split_off(a); t += &reindent(&x, ind) } }
        *o += &t;
    }
    fn stmts(&self, v: &[S], ind: usize, o: &mut String, loops: &mut Vec<(usize, bool)>) {
        let pad = "  ".repeat(ind);
        for s in v {
            match s {
                S::Assign(l, e) => *o += &format!("{pad}{};\n", self.assign(l, e)),
                S::Let(xs, None, _) => *o += &format!("{pad}let {};\n", xs.iter().map(|x| if (self.cell)(*x) { format!("{} = new Cell()", (self.names)(*x)) } else { (self.names)(*x) }).collect::<Vec<_>>().join(", ")),
                S::Let(xs, Some(e), c) => *o += &format!("{pad}{} {} = {};\n", if *c { "const" } else { "let" }, (self.names)(xs[0]), self.p(e, 2)),
                S::Expr(e) => *o += &format!("{pad}{};\n", self.e(e)),
                S::Check(c, m) => *o += &format!("{pad}if ({}) {};\n", self.e(c), self.e(m)),
                S::Return(None) => *o += &format!("{pad}return;\n"),
                S::Return(Some(e)) => *o += &format!("{pad}return {};\n", self.e(e)),
                S::Unreachable => *o += &format!("{pad}$unreachable();\n"),
                S::Break(l) => {
                    let inner = loops.last().map(|x| x.0) == Some(*l) && loops.last().map(|x| x.1) == Some(true);
                    *o += &if inner { format!("{pad}break;\n") } else { format!("{pad}break L{l};\n") }
                }
                S::Continue(l) => {
                    let inner = loops.iter().rev().find(|x| x.1 && x.0 < usize::MAX).map(|x| x.0) == Some(*l);
                    *o += &if inner { format!("{pad}continue;\n") } else { format!("{pad}continue L{l};\n") }
                }
                S::If(..) => { *o += &pad; self.ifs(s, ind, o, loops); *o += "\n" }
                S::Block(l, x) => { *o += &format!("{pad}L{l}: {{\n"); loops.push((*l, false)); self.body(x, ind + 1, o, loops); loops.pop(); *o += &format!("{pad}}}\n") }
                S::Loop(l, _) | S::While(l, ..) | S::DoWhile(l, ..) | S::For(l, ..) | S::ForOf(l, ..) => {
                    let x = lists(s).pop().unwrap();
                    let lab = if needs_label(x, *l) { format!("L{l}: ") } else { String::new() };
                    loops.push((*l, true));
                    match s {
                        S::Loop(..) => *o += &format!("{pad}{lab}for (;;) {{\n"),
                        S::ForOf(_, x, e, _) => *o += &format!("{pad}{lab}for (const {} of {}) {{\n", (self.names)(*x), self.e(e)),
                        S::While(_, c, _) => *o += &format!("{pad}{lab}while ({}) {{\n", self.e(c)),
                        S::For(_, i, c, u, _) => {
                            let part = |s: &S| { let mut t = String::new(); self.body(std::slice::from_ref(s), 0, &mut t, &mut vec![]); t.trim_end().trim_end_matches(';').to_string() };
                            *o += &format!("{pad}{lab}for ({}; {}; {}) {{\n", i.as_ref().map(|i| part(i)).unwrap_or_default(), self.e(c), part(&u[0]))
                        }
                        _ => *o += &format!("{pad}{lab}do {{\n"),
                    }
                    self.body(x, ind + 1, o, loops);
                    loops.pop();
                    *o += &match s { S::DoWhile(_, _, c) => format!("{pad}}} while ({});\n", self.e(c)), _ => format!("{pad}}}\n") };
                }
                S::Switch(e, cs, d) => {
                    *o += &format!("{pad}switch ({}) {{\n", self.e(e));
                    loops.push((usize::MAX, true));
                    let one = |k: String, v: &Vec<S>, last: bool, o: &mut String, loops: &mut Vec<(usize, bool)>| {
                        let braces = v.iter().any(|s| matches!(s, S::Let(..)));
                        *o += &format!("{pad}  {k}{}\n", if braces { " {" } else { "" });
                        self.body(v, ind + 2, o, loops);
                        if !ends(v) && !last { *o += &format!("{pad}    break;\n") }
                        if braces { *o += &format!("{pad}  }}\n") }
                    };
                    for (i, (k, v)) in cs.iter().enumerate() { one(k.iter().map(|k| format!("case {}:", self.e(k))).collect::<Vec<_>>().join(" "), v, d.is_none() && i + 1 == cs.len(), o, loops) }
                    if let Some(v) = d { one("default:".into(), v, true, o, loops) }
                    loops.pop();
                    *o += &format!("{pad}}}\n");
                }
            }
        }
    }
    fn ifs(&self, s: &S, ind: usize, o: &mut String, loops: &mut Vec<(usize, bool)>) {
        let S::If(c, a, d) = s else { unreachable!() };
        let pad = "  ".repeat(ind);
        if d.is_empty() && a.len() == 1 && matches!(a[0], S::Return(_) | S::Break(_) | S::Continue(_)) {
            let mut t = String::new(); self.body(a, 0, &mut t, loops);
            *o += &format!("if ({}) {}", self.e(c), t.trim_end()); return;
        }
        *o += &format!("if ({}) {{\n", self.e(c));
        self.body(a, ind + 1, o, loops);
        *o += &format!("{pad}}}");
        if let [s @ S::If(..)] = d.as_slice() { *o += " else "; self.ifs(s, ind, o, loops) }
        else if !d.is_empty() { *o += " else {\n"; self.body(d, ind + 1, o, loops); *o += &format!("{pad}}}") }
    }
}
/// Lines after the first came from an arrow printed at depth zero.
fn reindent(s: &str, ind: usize) -> String { let pad = "  ".repeat(ind); s.split('\n').enumerate().map(|(i, l)| if i == 0 || l.is_empty() { l.to_string() } else { format!("{pad}{l}") }).collect::<Vec<_>>().join("\n") }
/// Is there a jump to `l` from inside a nested loop or switch?
fn needs_label(x: &[S], l: usize) -> bool {
    fn go(x: &[S], l: usize, loops: bool, sw: bool) -> bool {
        x.iter().any(|s| match s {
            S::Break(k) => *k == l && (loops || sw),
            S::Continue(k) => *k == l && loops,
            S::Loop(..) | S::While(..) | S::DoWhile(..) | S::For(..) | S::ForOf(..) => lists(s).into_iter().any(|v| go(v, l, true, sw)),
            S::Switch(..) => lists(s).into_iter().any(|v| go(v, l, loops, true)),
            _ => lists(s).into_iter().any(|v| go(v, l, loops, sw)),
        })
    }
    // breaks out of the loop from inside a labelled block print with the label
    fn in_block(x: &[S], l: usize, blk: bool) -> bool {
        x.iter().any(|s| match s { S::Break(k) => *k == l && blk, S::Block(_, v) => in_block(v, l, true), S::Loop(..) | S::While(..) | S::DoWhile(..) | S::For(..) | S::ForOf(..) => false, _ => lists(s).into_iter().any(|v| in_block(v, l, blk)) })
    }
    go(x, l, false, false) || in_block(x, l, false)
}

const RESERVED: &[&str] = &["break","case","catch","class","const","continue","debugger","default","delete","do","else","enum","export","extends","false","finally","for","function","if","implements","import","in","instanceof","interface","let","new","null","package","private","protected","public","return","static","super","switch","this","throw","true","try","typeof","var","void","while","with","yield","await","async","arguments","eval","undefined","NaN","Infinity","Math","Number","BigInt","Array","Map","Object","String","Symbol","console","process","Elem","FieldRef","Cell","ZstIn","Slice","Vec","Dyn","Addr","ZstAddr","Obj","Copied","SliceIter","Text","RustPanic","Map","Set","WeakMap","Promise","Uint8Array","DataView","Error","JSON","Date","Reflect","Proxy","of","get","set",
    // the rest of JS's own globals, which imports (`#[wasm_bindgen] extern` blocks) may name
    "RangeError","TypeError","SyntaxError","ReferenceError","EvalError","URIError","AggregateError","Boolean","Function","WeakSet","WeakRef","FinalizationRegistry","ArrayBuffer","SharedArrayBuffer","Atomics","Int8Array","Uint8ClampedArray","Int16Array","Uint16Array","Int32Array","Uint32Array","Float32Array","Float64Array","BigInt64Array","BigUint64Array","Intl","Iterator","globalThis","queueMicrotask","setTimeout","clearTimeout","setInterval","clearInterval","structuredClone","isNaN","isFinite","parseInt","parseFloat","encodeURIComponent","decodeURIComponent","encodeURI","decodeURI","WebAssembly",
    // the browser's and Node's globals, which `js:` imports name as they are (`fetch(..)`, `location.reload()`): a
    // top-level function or class of the module with one of these names would be what they reach instead
    "fetch","Request","Response","Headers","URL","URLSearchParams","AbortController","AbortSignal","FormData","Blob","File","FileReader","TextEncoder","TextDecoder","ReadableStream","WritableStream","TransformStream","Event","EventTarget","CustomEvent","EventSource","WebSocket","Worker","SharedWorker","MessageChannel","MessagePort","BroadcastChannel","Notification","document","window","self","navigator","location","history","localStorage","sessionStorage","indexedDB","caches","crypto","performance","requestAnimationFrame","cancelAnimationFrame","requestIdleCallback","customElements","getComputedStyle","matchMedia","atob","btoa","Node","Element","HTMLElement","Document","Comment","DocumentFragment","MutationObserver","ResizeObserver","IntersectionObserver","Image","Audio","global","Buffer"];
pub fn is_reserved(s: &str) -> bool { RESERVED.contains(&s) }

pub fn print_func(f: &mut Func) -> Result<String, String> {
    optimize(f);
    finish_func(f)
}
pub fn finish_func(f: &mut Func) -> Result<String, String> { finish_func_locals(f).map(|x| x.0) }
/// The function's text, and the names its variables and parameters were given (never a global it uses).
pub fn finish_func_locals(f: &mut Func) -> Result<(String, HashSet<String>), String> {
    if std::env::var("JS_TREE").is_ok_and(|n| n == f.name) { for (i, b) in f.blocks.iter().enumerate() { eprintln!("b{i}: {:?} {:?}", b.s, b.t) } }
    let mut body = match structure(f) {
        Err(e) if e == "irreducible control flow" => { reducible(f); structure(f)? }
        r => r?,
    };
    if std::env::var("JS_TREE").is_ok_and(|n| n == f.name) { eprintln!("{body:#?}") }
    for _ in 0..60 {
        let mut ch = false;
        tidy(&mut body, &mut ch);
        ch |= drop_tail(&mut body, &[S::Return(None)]);
        if !ch { break }
    }
    let all = body.clone();
    let mut renames = vec![];
    fors(&mut body, &all, &mut renames);
    for (keep, from) in renames { if f.vars[from].name.is_some() && (f.vars[keep].name.is_none() || f.vars[keep].weak) { f.vars[keep].name = f.vars[from].name.clone() } }
    forofs(&mut body);
    expand_access(&mut body);
    // which globals may not be shadowed
    let mut used_globs = HashSet::new();
    fn scan(v: &[S], f: &mut dyn FnMut(&E)) { for s in v { if let S::For(_, Some(i), ..) = s { scan(std::slice::from_ref(i), f) } for e in own_exprs(s) { e.walk(f) } for l in lists(s) { scan(l, f) } } }
    let mut used = vec![0usize; f.vars.len()];
    // (and what a JS template's text names: a local may not hide the global it means, imports.rs `idents`)
    scan(&body, &mut |e| match e { E::Glob(g) => { used_globs.insert(g.split('.').next().unwrap().to_string()); } E::New(c, _) => { used_globs.insert(c.clone()); } E::Var(v) => used[*v] += 1,
        E::Inline(ps) => for p in ps { if let Part::Lit(l) = p { used_globs.extend(crate::imports::idents(l)) } }, _ => {} });
    let mut owned: HashSet<V> = HashSet::new();
    scan(&body, &mut |e| if let E::Arrow(ps, b, _) = e { owned.extend(ps.iter().copied()); for s in b { if let S::Let(vs, ..) = s { owned.extend(vs.iter().copied()) } } });
    for v in &owned { used[*v] += 1 }
    let live = liveness(f);
    let params: HashSet<V> = f.params.iter().copied().collect();
    // an unused trailing parameter keeps its position
    let mut names: HashMap<V, String> = HashMap::new();
    let mut taken: HashSet<String> = used_globs;
    let mut order: Vec<V> = f.params.clone();
    order.extend((0..f.vars.len()).filter(|v| used[*v] > 0 && !params.contains(v)));
    let mut tmp = 0;
    for v in order {
        let base = f.vars[v].name.clone().unwrap_or_else(|| { tmp += 1; format!("t{tmp}") });
        let base = if is_reserved(&base) { base + "_" } else if base.as_bytes().first().is_some_and(|c| c.is_ascii_digit()) { format!("_{base}") } else { base };
        let mut n = base.clone(); let mut k = 2;
        while !taken.insert(n.clone()) { n = format!("{base}{k}"); k += 1 }
        names.insert(v, n);
    }
    for v in (0..f.vars.len()).rev() {
        if used[v] == 0 || params.contains(&v) || bound_by_forof(&body, v) || owned.contains(&v) { continue }
        let total = body.iter().map(|s| ndefs(s, v)).sum();
        if f.vars[v].cell {
            // a cell is created where its scope begins
            place_cell(&mut body, v, &|h, x| live.has(h, x));
        } else { place(&mut body, v, total, &|h, x| live.has(h, x)) }
    }
    let nm = |v: V| names.get(&v).cloned().unwrap_or_else(|| format!("v{v}"));
    let cl = |v: V| f.vars[v].cell;
    let pr = Pr { names: &nm, cell: &cl };
    let mut o = String::new();
    if !f.comment.is_empty() { o += &format!("// {}\n", f.comment) }
    o += &format!("{}function {}({}) {{\n", if f.is_async { "async " } else { "" }, f.name, f.params.iter().map(|p| nm(*p)).collect::<Vec<_>>().join(", "));
    pr.body(&body, 1, &mut o, &mut vec![]);
    for_cells(&f.params, f, &nm, &mut o);
    Ok((o + "}\n", names.into_values().collect()))
}
/// Pointer reads and writes with their fast path written at each site. A shared `$at` sees every kind of array in the
/// program, which makes V8's keyed access in it slow (megamorphic); at the site, each access sees one kind.
fn expand_access(v: &mut Vec<S>) {
    let simple = |e: &E| matches!(e, E::Var(_) | E::Num(_));
    let test = |p: &E| E::Inline(vec![Part::Ex(p.clone()), Part::Lit(" instanceof ".into()), Part::Ex(glob("Elem"))]);
    let fast = |p: &E, n: &E| { let mut i = bin("+", mem(p.clone(), "o"), n.clone()); simp(&mut i); idx(mem(p.clone(), "b"), i) };
    for s in v.iter_mut() {
        for e in own_exprs_mut(s) {
            e.walk_mut(&mut |x| if let E::Call(g, a) = x { if **g == glob("$at") && (a.len() == 2 || a.len() == 3) && simple(&a[0]) && simple(&a[1]) {
                let orig = x.clone(); let E::Call(_, a) = &orig else { unreachable!() };
                *x = E::Cond(b(test(&a[0])), b(fast(&a[0], &a[1])), b(orig.clone()));
            } })
        }
        for l in lists_mut(s) { expand_access(l) }
        if let S::Expr(E::Call(g, a)) = &*s { if **g == glob("$setAt") && a.len() == 4 && simple(&a[0]) && simple(&a[1]) {
            let st = S::Assign(fast(&a[0], &a[1]), a[3].clone());
            *s = S::If(test(&a[0]), vec![st], vec![s.clone()]);
        } }
    }
}
fn for_cells(_: &[V], _: &Func, _: &dyn Fn(V) -> String, _: &mut String) {}
fn place_cell(v: &mut Vec<S>, x: V, live: &dyn Fn(usize, V) -> bool) {
    let hits: Vec<usize> = (0..v.len()).filter(|i| refs(&v[*i], x)).collect();
    let Some(&first) = hits.first() else { return };
    if hits.len() == 1 {
        let carried = match &v[first] { S::Loop(l, _) | S::While(l, ..) | S::DoWhile(l, ..) | S::For(l, ..) | S::ForOf(l, ..) => live(*l, x), _ => false };
        let own = own_exprs(&v[first]).iter().any(|e| e.count(x) > 0) || matches!(&v[first], S::For(_, Some(i), ..) if refs(i, x));
        if !carried && !own {
            let mut ls = lists_mut(&mut v[first]);
            let inside: Vec<usize> = (0..ls.len()).filter(|i| ls[*i].iter().any(|s| refs(s, x))).collect();
            if inside.len() == 1 { place_cell(ls[inside[0]], x, live); return }
        }
    }
    if let S::Assign(E::Mem(o, g), e) = &v[first] {
        if g == "$v" && **o == E::Var(x) && e.count(x) == 0 { v[first] = S::Let(vec![x], Some(E::New("Cell".into(), vec![e.clone()])), true); return }
    }
    v.insert(first, S::Let(vec![x], Some(E::New("Cell".into(), vec![])), true));
}
pub fn exprs_mut(s: &mut S) -> Vec<&mut E> { own_exprs_mut(s) }

#[cfg(test)]
mod tests {
    use super::*;
    fn v(n: &str) -> VarInfo { VarInfo { name: Some(n.into()), ..VarInfo::default() } }
    #[test]
    fn gcd() {
        // bb1: if b === 0 -> bb3 else bb2; bb2: t = b; b = a % b; a = t; goto bb1; bb3: r = a; return r
        let (a, c, t, r) = (0, 1, 2, 3);
        let mut f = Func { big_fields: Default::default(), tags: Default::default(), fields: Default::default(), is_async: false, name: "gcd".into(), params: vec![a, c], vars: vec![v("a"), v("b"), v("t"), VarInfo::default()], comment: String::new(), blocks: vec![
            Blk { s: vec![], t: T::Goto(1) },
            Blk { s: vec![], t: T::If(bin("===", E::Var(c), num(0)), 3, 2) },
            Blk { s: vec![S::Assign(E::Var(t), E::Var(c)), S::Assign(E::Var(c), bin("%", E::Var(a), E::Var(c))), S::Assign(E::Var(a), E::Var(t))], t: T::Goto(1) },
            Blk { s: vec![S::Assign(E::Var(r), E::Var(a))], t: T::Return(Some(E::Var(r))) },
        ] };
        let s = print_func(&mut f).unwrap();
        println!("{s}");
        assert!(s.contains("while (b !== 0) {") && s.contains("return a;") && s.contains("const t = b;"));
    }
}
