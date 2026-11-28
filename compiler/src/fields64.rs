//! u64 and i64 fields of plain structs stored as two 32-bit numbers (`v0$lo`, `v0$hi`) instead of one BigInt.
//!
//! Functions that do 64-bit arithmetic already work on halves (pairs.rs) and meet BigInt values through the 8-byte
//! scratch buffer: `$B[0] = o.v0` then `$I[0]`/`$I[1]`, and `$I[0] = ..; $I[1] = ..; o.v0 = $B[0]`. With the field kept
//! as halves, those become plain number moves, with no BigInt made at all; SipHash's state is the case this is for.
//! Code that wants the BigInt (formatting, comparisons in BigInt code) builds it from the halves when it reads.
//!
//! A field name is split only where that is safe to decide by name: it is a 64-bit integer in every class that has it,
//! every such class is a plain struct (not an enum's variant, not used through raw memory or byte layouts), it never
//! appears as a string (a pointer to the field, `$field`, a byte layout), no pointer to it is taken (`&mut o.v0`), and
//! every access is on an object that can be named twice.
use crate::js::*;
use std::collections::{HashMap, HashSet};

fn half(i: u32) -> E { idx(glob("$I"), num(i)) }
// the buffer of this pass's own conversions, apart from pairs.rs's $B/$I
fn scratch2(signed: bool) -> E { idx(glob(if signed { "$S2" } else { "$B2" }), num(0)) }
fn half2(i: u32) -> E { idx(glob("$I2"), num(i)) }
fn is_scratch(e: &E) -> bool { matches!(e, E::Idx(a, z) if matches!(&**a, E::Glob(g) if g == "$B" || g == "$S") && **z == E::Num(0.0)) }
/// an object expression that can be evaluated twice: a variable, a global, a field of one
fn simple(e: &E) -> bool { match e { E::Var(_) | E::Glob(_) => true, E::Mem(o, _) => simple(o), _ => false } }

/// Names that must not be split, from one function: strings, pointers to fields, accesses through complex objects.
pub fn exclusions(f: &Func, names: &HashMap<String, bool>, out: &mut HashSet<String>) {
    let mut go = |e: &E| e.walk(&mut |x| match x {
        E::Str(s) => { if names.contains_key(s) { out.insert(s.clone()); } }
        E::Obj(kv) => for (k, _) in kv { if names.contains_key(k) { out.insert(k.clone()); } },
        E::Ref(p) => if let E::Mem(_, n) = &**p { if names.contains_key(n) { out.insert(n.clone()); } },
        E::Mem(o, n) => if names.contains_key(n) && !simple(o) { out.insert(n.clone()); },
        // a write inside an arrow's body is not rewritten (only expressions are, there)
        E::Arrow(_, body, _) => for s in body { if let S::Assign(E::Mem(_, n), _) = s { if names.contains_key(n) { out.insert(n.clone()); } } },
        _ => {}
    });
    for bl in &f.blocks { for s in &bl.s { for e in stmt_exprs(s) { go(e) } } if let Some(e) = bl.t.expr() { go(e) } }
}
/// Strings anywhere in a constant (byte layouts name their fields)
pub fn exclusions_e(e: &E, names: &HashMap<String, bool>, out: &mut HashSet<String>) {
    e.walk(&mut |x| match x { E::Str(s) if names.contains_key(s) => { out.insert(s.clone()); } E::Obj(kv) => for (k, _) in kv { if names.contains_key(k) { out.insert(k.clone()); } }, _ => {} });
}
fn stmt_exprs(s: &S) -> Vec<&E> { match s { S::Assign(l, e) => vec![l, e], S::Expr(e) => vec![e], S::Check(c, m) => vec![c, m], _ => vec![] } }

/// Rewrites every access to a split field in one function.
pub fn split(f: &mut Func, split: &HashMap<String, bool>) -> bool {
    if split.is_empty() { return false }
    let mut changed = false;
    // a read in an expression: the BigInt from the halves
    let read = |e: &mut E, ch: &mut bool| e.walk_mut(&mut |x| {
        if let E::Mem(o, n) = x { if let Some(&signed) = split.get(n.as_str()) {
            let o = (**o).clone();
            *x = call(if signed { "$sbig64" } else { "$big64" }, vec![mem(o.clone(), &format!("{n}$lo")), mem(o, &format!("{n}$hi"))]);
            *ch = true;
        } }
    });
    for bl in f.blocks.iter_mut() {
        let mut out = vec![];
        for s in std::mem::take(&mut bl.s) {
            match s {
                // `$B[0] = o.f` (pairs.rs reading the field): the halves straight into the buffer's halves
                S::Assign(l, E::Mem(o, n)) if is_scratch(&l) && split.contains_key(n.as_str()) => {
                    out.push(S::Assign(half(0), mem((*o).clone(), &format!("{n}$lo"))));
                    out.push(S::Assign(half(1), mem(*o, &format!("{n}$hi"))));
                    changed = true;
                }
                // `o.f = $B[0]` (pairs.rs writing it): the buffer's halves
                S::Assign(E::Mem(o, n), r) if is_scratch(&r) && split.contains_key(n.as_str()) => {
                    out.push(S::Assign(mem((*o).clone(), &format!("{n}$lo")), half(0)));
                    out.push(S::Assign(mem(*o, &format!("{n}$hi")), half(1)));
                    changed = true;
                }
                // any other write: through the buffer
                S::Assign(E::Mem(o, n), mut r) if split.contains_key(n.as_str()) => {
                    let signed = split[n.as_str()];
                    read(&mut r, &mut changed);
                    out.push(S::Assign(scratch2(signed), r));
                    out.push(S::Assign(mem((*o).clone(), &format!("{n}$lo")), half2(0)));
                    out.push(S::Assign(mem(*o, &format!("{n}$hi")), half2(1)));
                    changed = true;
                }
                mut s => {
                    match &mut s {
                        S::Assign(l, r) => { if !matches!(l, E::Var(_)) { for k in l.kids_mut() { read(k, &mut changed) } } read(r, &mut changed) }
                        S::Expr(e) => read(e, &mut changed),
                        S::Check(c, m) => { read(c, &mut changed); read(m, &mut changed) }
                        _ => {}
                    }
                    out.push(s);
                }
            }
        }
        bl.s = out;
        if let Some(e) = bl.t.expr_mut() { read(e, &mut changed) }
    }
    changed
}

/// Late clean-ups of the 8-byte buffer pairs.rs and this pass leave: a constant stored into it is its two halves;
/// a half stored and then read in the same block is the value stored; a half stored twice with no read between
/// keeps only the second; and `$bytes8($B[0])` copies the buffer's bytes instead of reading a BigInt.
pub fn scratch_cleanup(f: &mut Func) {
    let is_half = |e: &E, k: u32| matches!(e, E::Idx(a, i) if matches!(&**a, E::Glob(g) if g == "$I") && **i == E::Num(k as f64));
    for bl in f.blocks.iter_mut() {
        let mut out: Vec<S> = vec![];
        // known value of $I[0], $I[1]
        let mut known: [Option<E>; 2] = [None, None];
        for s in std::mem::take(&mut bl.s) {
            let mut s = s;
            // a BigInt constant stored: its halves
            if let S::Assign(l, E::Big(k)) = &s { if is_scratch(l) { if let Ok(k) = k.parse::<i128>() { if (-(1i128 << 63)..(1i128 << 64)).contains(&k) {
                let u = k as u64;
                let (lo, hi) = ((u & 0xffff_ffff) as u32 as i32, (u >> 32) as u32 as i32);
                for (i, h) in [(0, lo), (1, hi)] { out.push(S::Assign(half(i), num(h))); known[i as usize] = Some(num(h)); }
                continue;
            } } } }
            // reads of a known half; the byte copy of the buffer
            let mut uses_buffer = false;
            let mut fix = |e: &mut E| e.walk_mut(&mut |x| {
                for k in 0..2 { if is_half(x, k) { if let Some(v) = &known[k as usize] { *x = v.clone(); return } uses_buffer = true } }
                if let E::Call(g, a) = x { if matches!(&**g, E::Glob(n) if n == "$bytes8") && a.len() == 1 && is_scratch(&a[0]) { *x = call("$bytesScratch", vec![]); uses_buffer = true } }
                if is_scratch(x) { uses_buffer = true }
            });
            match &mut s {
                S::Assign(l, r) => { fix(r); if !matches!(l, E::Var(_)) && !is_half(l, 0) && !is_half(l, 1) { for k in l.kids_mut() { fix(k) } } }
                S::Expr(e) => fix(e),
                S::Check(c, m) => { fix(c); fix(m) }
                _ => {}
            }
            // what the statement changes
            let calls = { let mut c = false; for e in stmt_exprs(&s) { e.walk(&mut |x| if matches!(x, E::Call(..) | E::New(..)) { c = true }) } c };
            match &s {
                S::Assign(l, r) if is_half(l, 0) || is_half(l, 1) => {
                    let k = if is_half(l, 0) { 0 } else { 1 };
                    // the earlier store of the same half, never read: gone
                    if !uses_buffer { if let Some(j) = out.iter().rposition(|p| matches!(p, S::Assign(pl, pr) if is_half(pl, k) && fx(pr).pure())) {
                        let between_reads = out[j + 1..].iter().any(|p| { let mut r = false; for e in stmt_exprs(p) { e.walk(&mut |x| if is_half(x, 0) || is_half(x, 1) || is_scratch(x) || matches!(x, E::Call(..) | E::New(..)) { r = true }) } r });
                        if !between_reads { out.remove(j); }
                    } }
                    known[k as usize] = if matches!(r, E::Num(_) | E::Var(_)) || matches!(r, E::Mem(o, _) if simple(o)) { Some(r.clone()) } else { None };
                    if calls { known = [None, None]; if matches!(r, E::Num(_) | E::Var(_)) { known[k as usize] = Some(r.clone()) } }
                }
                S::Assign(l, _) if is_scratch(l) => known = [None, None],
                S::Assign(E::Var(v), _) => { let v = *v; for k in known.iter_mut() { if k.as_ref().is_some_and(|e| e.count(v) > 0) { *k = None } } if calls { known = [None, None] } }
                // a write to memory or a call may change what a known field read was, or the buffer
                _ => known = [None, None],
            }
            out.push(s);
        }
        bl.s = out;
    }
}
