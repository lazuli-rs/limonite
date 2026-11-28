//! V8 leaves a function unoptimized when its bytecode is over 60 KB (`--max-optimized-bytecode-size`), and such a
//! function runs many times slower. Fully unrolled code gets there: SHA-512's 80 rounds, each with 64-bit arithmetic on
//! 32-bit halves, are one 150 KB function. Here a long run of straight-line statements moves into a function of its
//! own: the variables it reads become parameters, and the ones it sets that are needed afterwards come back as its
//! result.
use crate::js::*;

/// expression nodes in a function above which it is split (about 40 KB of bytecode)
const LIMIT: usize = 12000;
/// expression nodes in each part
const PART: usize = 4000;

fn stmt_size(s: &S) -> usize { match s { S::Assign(l, e) => size(l) + size(e), S::Expr(e) => size(e), S::Check(c, m) => size(c) + size(m), _ => 1 } }
/// a statement that can move into another function as it is
fn movable(s: &S) -> bool {
    let ok = |e: &E| { let mut ok = true; e.walk(&mut |x| if matches!(x, E::Arrow(..)) || is_await(x) || matches!(x, E::Glob(g) if g == "this" || g == "arguments") { ok = false }); ok };
    match s { S::Assign(l, e) => ok(l) && ok(e), S::Expr(e) => ok(e), S::Check(c, m) => ok(c) && ok(m), _ => false }
}
fn uses(s: &S, out: &mut Vec<V>) {
    let mut add = |e: &E| e.walk(&mut |x| if let E::Var(v) = x { out.push(*v) });
    match s { S::Assign(E::Var(_), e) => add(e), S::Assign(l, e) => { add(l); add(e) } S::Expr(e) => add(e), S::Check(c, m) => { add(c); add(m) } _ => {} }
}

/// Splits `f` if it is too large; returns the new functions.
pub fn split(f: &mut Func) -> Vec<Func> {
    if f.is_async { return vec![] }
    let total: usize = f.blocks.iter().map(|b| b.s.iter().map(stmt_size).sum::<usize>() + b.t.expr().map(size).unwrap_or(0)).sum();
    if total <= LIMIT { return vec![] }
    let live = liveness(f);
    let mut parts = vec![];
    for bi in 0..f.blocks.len() {
        if f.blocks[bi].s.iter().map(stmt_size).sum::<usize>() < PART * 3 / 2 { continue }
        let after_block = live.out(f, bi);
        let old = std::mem::take(&mut f.blocks[bi].s);
        let term_uses: Vec<V> = { let mut v = vec![]; if let Some(e) = f.blocks[bi].t.expr() { e.walk(&mut |x| if let E::Var(u) = x { v.push(*u) }) } v };
        // runs of movable statements, cut into parts
        let mut out: Vec<S> = vec![];
        let mut i = 0;
        while i < old.len() {
            if !movable(&old[i]) { out.push(old[i].clone()); i += 1; continue }
            let mut j = i; let mut sz = 0;
            while j < old.len() && movable(&old[j]) && sz < PART { sz += stmt_size(&old[j]); j += 1 }
            // a small run (or the rest of a long one) stays where it is
            if sz < PART / 4 { out.extend(old[i..j].iter().cloned()); i = j; continue }
            let piece = &old[i..j];
            // read before being set in the piece: parameters
            let mut set = vec![false; f.vars.len()];
            let mut ins: Vec<V> = vec![];
            for s in piece {
                let mut u = vec![]; uses(s, &mut u);
                for v in u { if !set[v] && !ins.contains(&v) { ins.push(v) } }
                if let S::Assign(E::Var(v), _) = s { set[*v] = true }
            }
            // set in the piece and needed later: results
            let mut later = vec![false; f.vars.len()];
            for s in &old[j..] { let mut u = vec![]; uses(s, &mut u); if let S::Assign(E::Var(v), _) = s { u.push(*v) } for v in u { later[v] = true } }
            for v in &term_uses { later[*v] = true }
            let outs: Vec<V> = (0..f.vars.len()).filter(|&v| set[v] && (later[v] || bit(&after_block, v))).collect();
            let name = format!("{}${}", f.name, parts.len() + 1);
            let mut body = piece.to_vec();
            let ret = match outs.as_slice() { [] => None, [v] => Some(E::Var(*v)), vs => Some(E::Arr(vs.iter().map(|v| E::Var(*v)).collect())) };
            // a parameter set in the piece is that function's own variable; the caller's copy is unchanged unless returned
            parts.push(Func { big_fields: f.big_fields.clone(), tags: f.tags.clone(), fields: f.fields.clone(), name: name.clone(), params: ins.clone(), vars: f.vars.clone(), blocks: vec![Blk { s: std::mem::take(&mut body), t: T::Return(ret) }], comment: String::new(), is_async: false });
            let c = E::Call(b(E::Glob(name)), ins.iter().map(|v| E::Var(*v)).collect());
            match outs.as_slice() {
                [] => out.push(S::Expr(c)),
                [v] => out.push(S::Assign(E::Var(*v), c)),
                vs => {
                    f.vars.push(VarInfo::default());
                    let r = f.vars.len() - 1;
                    out.push(S::Assign(E::Var(r), c));
                    for (k, v) in vs.iter().enumerate() { out.push(S::Assign(E::Var(*v), idx(E::Var(r), num(k as f64)))) }
                }
            }
            i = j;
        }
        f.blocks[bi].s = out;
    }
    parts
}
