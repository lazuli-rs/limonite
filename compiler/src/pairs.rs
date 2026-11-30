//! Inside functions that mix bits, 64-bit integers become two 32-bit numbers (`lo`, `hi`, both as signed 32-bit).
//! Everywhere else they stay BigInt. The two forms meet through one shared 8-byte buffer: `$B[0]` and `$I[0..2]`.
use crate::js::*;
use std::collections::HashMap;

struct P<'a> { f: &'a mut Func, map: HashMap<V, (V, V)>, out: Vec<S>, last: Option<(E, E, bool, E)> }
fn i32_(e: E) -> E { if is_i32(&e) { e } else { let mut x = bin("|", e, num(0)); simp(&mut x); x } }
fn u32_(e: E) -> E { let mut x = bin(">>>", e, num(0)); simp(&mut x); x }
fn is_glob(e: &E, g: &str) -> bool { matches!(e, E::Glob(x) if x == g) }
fn big_lit(e: &E) -> Option<i128> { if let E::Big(s) = e { s.parse().ok() } else { None } }
/// `BigInt(n) & 63n`, a 64-bit shift by a variable amount: n
fn var_shift(e: &E) -> Option<E> {
    let E::Bin("&", c, m) = e else { return None };
    if **m != E::Big("63".into()) { return None }
    let E::Call(g, a) = &**c else { return None };
    if !is_glob(g, "BigInt") || a.len() != 1 { return None }
    Some(a[0].clone())
}

thread_local!(static BIG: std::cell::RefCell<HashMap<String, bool>> = Default::default());
/// 64-bit value? Some(signed)
fn ty(e: &E, vars: &[VarInfo]) -> Option<bool> {
    match e {
        E::Var(v) => match vars[*v].big { 64 => Some(false), -64 => Some(true), _ => None },
        E::Call(f, a) => match &**f {
            E::Glob(g) if (g == "BigInt.asUintN" || g == "BigInt.asIntN") => if a[0] == E::Num(64.0) { Some(g == "BigInt.asIntN") } else { None },
            E::Glob(g) if (g == "$rotlBig" || g == "$rotrBig") && a[2] == E::Num(64.0) => Some(false),
            _ => None,
        },
        E::Mem(_, n) => BIG.with(|b| b.borrow().get(n).copied()),
        // 64-bit when both operands are known to fit 64 bits, with one signedness: in Rust both have the operation's
        // type, but a widening cast (`v as i128`) is no code in JS, so a 64-bit variable can be an operand of a 128-bit
        // operation whose other operand is wider (`(f as i128) ^ (v as i128)`, found by fuzz/run.mjs). Two such values
        // combined with &, | or ^ still fit 64 bits; a literal, or a number made a BigInt, fits as well.
        E::Bin("&" | "|" | "^", x, y) => both64(x, y, vars),
        E::Bin(">>", x, _) => ty(x, vars),
        // both sides: one may be something else (`Ok(v)` or an Err, an enum's value or its other variant), unless a literal
        E::Cond(_, x, y) => if wide(x, vars) || wide(y, vars) { None } else { match (ty(x, vars), ty(y, vars)) { (Some(a), _) if ty(y, vars).is_some() || big_lit(y).is_some() => Some(a), (None, Some(c)) if big_lit(x).is_some() => Some(c), _ => None } },
        _ => None,
    }
}
/// Two operands of one operation that both fit 64 bits, with one signedness (that signedness): both known to, or one
/// known and the other a value that does (a literal, a number made a BigInt). An operand of a 128-bit operation can be
/// a widened 64-bit variable beside a wider value (`(v as i128) < w`), as a widening cast is no code in JS.
fn both64(x: &E, y: &E, vars: &[VarInfo]) -> Option<bool> {
    if wide(x, vars) || wide(y, vars) { return None }
    match (ty(x, vars), ty(y, vars)) {
        (Some(a), Some(c)) if a == c => Some(a),
        (Some(a), None) if fits64(y, a) => Some(a),
        (None, Some(c)) if fits64(x, c) => Some(c),
        _ => None,
    }
}
/// a value that fits 64 bits of this signedness, whatever expression it is in: a literal in range, or a JS number
/// made a BigInt (`BigInt(x)`: at most 53 bits)
fn fits64(e: &E, signed: bool) -> bool {
    match e {
        E::Big(_) => big_lit(e).is_some_and(|n| if signed { (i64::MIN as i128..=i64::MAX as i128).contains(&n) } else { (0..=u64::MAX as i128).contains(&n) }),
        E::Call(f, a) => is_glob(f, "BigInt") && a.len() == 1 && !matches!(a[0], E::Big(_)),
        _ => false,
    }
}
/// known to be wider than 64 bits (a 128-bit BigInt)
fn wide(e: &E, vars: &[VarInfo]) -> bool {
    match e {
        E::Var(v) => vars[*v].big.abs() > 64,
        E::Call(f, a) => matches!(&**f, E::Glob(g) if g == "BigInt.asUintN" || g == "BigInt.asIntN") && matches!(a[0], E::Num(n) if n > 64.0),
        E::Bin("<<", _, n) => matches!(**n, E::Big(ref k) if k.parse::<u32>().is_ok_and(|k| k >= 64)),
        E::Bin("&" | "|" | "^" | "+" | "-" | "*", x, y) => wide(x, vars) || wide(y, vars),
        E::Bin(">>", x, _) => wide(x, vars),
        E::Cond(_, x, y) => wide(x, vars) || wide(y, vars),
        _ => false,
    }
}
fn mixing(e: &E, vars: &[VarInfo]) -> usize {
    let mut n = 0;
    e.walk(&mut |x| match x {
        E::Bin("^" | "<<" | ">>" | "|" | "&", a, c) if ty(a, vars).is_some() || ty(c, vars).is_some() => n += 1,
        E::Call(f, a) if matches!(&**f, E::Glob(g) if g == "$rotlBig" || g == "$rotrBig") && a[2] == E::Num(64.0) => n += 2,
        E::Un("~", a) if ty(a, vars).is_some() => n += 1,
        E::Call(f, a) if is_glob(f, "BigInt.asUintN") && a[0] == E::Num(64.0) && matches!(a[1], E::Bin("*", ..)) => n += 1000,
        // a 128-bit expression cut to 64 bits, which can be done on four 32-bit limbs
        E::Call(f, a) if is_glob(f, "BigInt.asUintN") && a[0] == E::Num(64.0) && wide(&a[1], vars) => n += 2,
        _ => {}
    });
    n
}

impl P<'_> {
    fn tmp(&mut self, e: E) -> E { match e { E::Num(_) | E::Var(_) => e, e => { self.f.vars.push(VarInfo::default()); let v = self.f.vars.len() - 1; self.out.push(S::Assign(E::Var(v), e)); E::Var(v) } } }
    /// Any BigInt expression as a pair.
    fn from_big(&mut self, e: E) -> (E, E) {
        match &e {
            // 8 bytes as two 32-bit loads; 8 copies of a byte as two 32-bit splats
            E::Call(f, a) if is_glob(f, "$load64") && a.len() == 1 => {
                let p = self.tmp(a[0].clone());
                let l = self.tmp(i32_(call("$load32", vec![p.clone()])));
                let h = self.tmp(i32_(call("$load32", vec![p, num(4)])));
                return (l, h);
            }
            E::Call(f, a) if is_glob(f, "$splat64") && a.len() == 1 => {
                let x = self.tmp(call("Math.imul", vec![bin("&", a[0].clone(), num(255)), num(16843009)]));
                return (x.clone(), x);
            }
            _ => {}
        }
        self.out.push(S::Assign(idx(glob("$B"), num(0)), e));
        let l = self.tmp(idx(glob("$I"), num(0)));
        let h = self.tmp(idx(glob("$I"), num(1)));
        (l, h)
    }
    fn to_big(&mut self, (l, h): (E, E), signed: bool) -> E {
        if let (E::Num(l), E::Num(h)) = (&l, &h) { let v = ((*h as i64 as u64) << 32) | (*l as i64 as u64 & 0xffff_ffff); return E::Big(if signed { (v as i64).to_string() } else { v.to_string() }) }
        if let Some((a, c, sg, e)) = &self.last { if *a == l && *c == h && *sg == signed { return e.clone() } }
        let key = (l.clone(), h.clone());
        self.out.push(S::Assign(idx(glob("$I"), num(0)), l));
        self.out.push(S::Assign(idx(glob("$I"), num(1)), h));
        self.f.vars.push(VarInfo::default());
        let v = self.f.vars.len() - 1;
        self.out.push(S::Assign(E::Var(v), idx(glob(if signed { "$S" } else { "$B" }), num(0))));
        if let (E::Var(_), E::Var(_)) = (&key.0, &key.1) { self.last = Some((key.0, key.1, signed, E::Var(v))) }
        E::Var(v)
    }
    /// The pair for `e`, if its operations can be done on halves.
    fn lower(&mut self, e: &E) -> Option<(E, E)> {
        Some(match e {
            E::Var(v) => { let (l, h) = self.map.get(v)?; (E::Var(*l), E::Var(*h)) }
            E::Big(_) => { let n = big_lit(e)?; (num(n as i32), num((n >> 32) as i32)) }
            E::Call(f, a) => {
                let E::Glob(g) = &**f else { return None };
                match g.as_str() {
                    "BigInt.asUintN" | "BigInt.asIntN" if a[0] == E::Num(64.0) => return self.lower_wrapped(&a[1]),
                    "BigInt.asUintN" => { // a smaller width of a 64-bit value
                        let E::Num(n) = a[0] else { return None };
                        if n > 32.0 { return None }
                        let (l, _) = self.lower_any(&a[1])?;
                        (if n == 32.0 { l } else { bin("&", l, num(2f64.powi(n as i32) - 1.0)) }, num(0))
                    }
                    "BigInt" => {
                        let x = self.rewrite(a[0].clone());
                        let x = self.tmp(x);
                        let hi = if is_u32(&x) { num(0) } else { E::Cond(b(bin("<", x.clone(), num(0))), b(num(-1)), b(num(0))) };
                        (i32_(x), hi)
                    }
                    "$rotlBig" | "$rotrBig" if a[2] == E::Num(64.0) => {
                        let E::Num(n) = a[1] else { return None };
                        let n = (n as i64).rem_euclid(64) as u32;
                        let n = if g == "$rotlBig" { n } else { (64 - n) % 64 };
                        let (l, h) = self.lower_any(&a[0])?;
                        let (l, h) = (self.tmp(l), self.tmp(h));
                        rotl(l, h, n)
                    }
                    _ => return None,
                }
            }
            E::Bin(op @ ("&" | "|" | "^"), x, y) => {
                if ty(e, &self.f.vars).is_none() { return None }
                let (a, c) = (self.lower_any(x)?, self.lower_any(y)?);
                (bits(op, a.0, c.0), bits(op, a.1, c.1))
            }
            E::Bin(">>", x, n) if var_shift(n).is_some() => {
                let s = ty(x, &self.f.vars)?;
                let k = var_shift(n).unwrap();
                let (l, h) = self.lower_any(x)?;
                let (l, h) = (self.tmp(l), self.tmp(h));
                let k = self.rewrite(k);
                let t = self.tmp(bin("&", k, num(63)));
                let small = bin("<", t.clone(), num(32));
                let hi_shift = |h: E, by: E| if s { bin(">>", h, by) } else { bin(">>>", h, by) };
                // n == 0 by itself: `x << 32` is `x << 0` in JS
                let lo_small = E::Cond(b(bin("===", t.clone(), num(0))), b(l.clone()), b(bin("|", bin(">>>", l, t.clone()), bin("<<", h.clone(), bin("-", num(32), t.clone())))));
                let lo = E::Cond(b(small.clone()), b(lo_small), b(i32_(hi_shift(h.clone(), bin("-", t.clone(), num(32))))));
                let hi = E::Cond(b(small), b(i32_(hi_shift(h.clone(), t))), b(if s { bin(">>", h, num(31)) } else { num(0) }));
                (lo, hi)
            }
            E::Bin(">>", x, n) => {
                let n = big_lit(n)?; if !(0..64).contains(&n) { return None }
                let s = ty(x, &self.f.vars)?;
                let (l, h) = self.lower_any(x)?;
                let (l, h) = (self.tmp(l), self.tmp(h));
                shr(l, h, n as u32, s)
            }
            E::Cond(c, x, y) if ty(e, &self.f.vars).is_some() => {
                let c = self.rewrite((**c).clone());
                let n = self.out.len();
                let (x, y) = (self.lower(x)?, self.lower(y)?);
                if self.out.len() != n { { self.out.truncate(n); self.last = None }; return None } // a branch needed statements of its own
                let c = self.tmp(c);
                (E::Cond(b(c.clone()), b(x.0), b(y.0)), E::Cond(b(c), b(x.1), b(y.1)))
            }
            _ => return None,
        })
    }
    /// The argument of `asUintN(64, ..)`: operations that would overflow 64 bits.
    fn lower_wrapped(&mut self, e: &E) -> Option<(E, E)> {
        // a 128-bit expression cut to 64 bits: its low two of four 32-bit limbs
        if wide(e, &self.f.vars) {
            let n = self.out.len();
            if let Some(q) = self.lower_q(e) { let [l, h, _, _] = q; return Some((l, h)) }
            self.out.truncate(n); self.last = None;
        }
        match e {
            E::Bin("+", x, y) | E::Bin("-", x, y) => {
                let sub = matches!(e, E::Bin("-", ..));
                let (a, c) = (self.lower_any(x)?, self.lower_any(y)?);
                let (al, ah, cl, ch) = (self.tmp(a.0), self.tmp(a.1), self.tmp(c.0), self.tmp(c.1));
                if sub {
                    let borrow = E::Cond(b(bin("<", u32_(al.clone()), u32_(cl.clone()))), b(num(1)), b(num(0)));
                    Some((i32_(bin("-", al, cl)), i32_(bin("-", bin("-", ah, ch), borrow))))
                } else {
                    let s = self.tmp(bin("+", u32_(al), u32_(cl)));
                    let carry = E::Cond(b(bin(">", s.clone(), num(4294967295u32))), b(num(1)), b(num(0)));
                    Some((bin("|", s, num(0)), i32_(bin("+", bin("+", ah, ch), carry))))
                }
            }
            E::Bin("*", x, y) => {
                let (a, c) = (self.lower_any(x)?, self.lower_any(y)?);
                let (al, ah, cl, ch) = (self.tmp(a.0), self.tmp(a.1), self.tmp(c.0), self.tmp(c.1));
                let im = |x: &E, y: &E| if *x == E::Num(0.0) || *y == E::Num(0.0) { num(0) } else { call("Math.imul", vec![x.clone(), y.clone()]) };
                let hi = bin("+", bin("+", call("$mulhi", vec![al.clone(), cl.clone()]), im(&ah, &cl)), im(&al, &ch));
                Some((im(&al, &cl), i32_(hi)))
            }
            E::Bin("<<", x, n) if var_shift(n).is_some() => {
                let k = var_shift(n).unwrap();
                let (l, h) = self.lower_any(x)?;
                let (l, h) = (self.tmp(l), self.tmp(h));
                let k = self.rewrite(k);
                let t = self.tmp(bin("&", k, num(63)));
                let small = bin("<", t.clone(), num(32));
                let hi_small = E::Cond(b(bin("===", t.clone(), num(0))), b(h.clone()), b(bin("|", bin("<<", h, t.clone()), bin(">>>", l.clone(), bin("-", num(32), t.clone())))));
                let lo = E::Cond(b(small.clone()), b(bin("<<", l.clone(), t.clone())), b(num(0)));
                let hi = E::Cond(b(small), b(hi_small), b(bin("<<", l, bin("-", t, num(32)))));
                Some((lo, hi))
            }
            E::Bin("<<", x, n) => {
                let n = big_lit(n)?; if !(0..64).contains(&n) { return None }
                let (l, h) = self.lower_any(x)?;
                let (l, h) = (self.tmp(l), self.tmp(h));
                Some(shl(l, h, n as u32))
            }
            E::Un("~", x) => { let (l, h) = self.lower_any(x)?; Some((E::Un("~", b(l)), E::Un("~", b(h)))) }
            E::Un("-", x) => { let z = E::Bin("-", b(E::Big("0".into())), x.clone()); self.lower_wrapped(&z) }
            e => self.lower_any(e),
        }
    }
    /// A u128 expression as four 32-bit limbs, lowest first, each a signed 32-bit number. Only expressions built from
    /// values known to be 64-bit (or literals) are lowered, so no 128-bit value goes through the 64-bit buffer.
    fn lower_q(&mut self, e: &E) -> Option<[E; 4]> {
        match e {
            E::Call(f, a) if is_glob(f, "BigInt.asUintN") && a[0] == E::Num(128.0) => self.lower_qw(&a[1]),
            E::Big(s) => { let n: u128 = s.parse().ok()?; Some([0, 1, 2, 3].map(|i| num((n >> (32 * i)) as u32 as i32))) }
            E::Bin(">>", x, k) => {
                let q = self.lower_q(x)?;
                if let Some(k) = big_lit(k) { if !(0..128).contains(&k) { return None } let q = self.tmps(q); return Some(shr_q(q, k as u32)) }
                // `x >> (BigInt(n) & 127n)`
                let E::Bin("&", n, m) = &**k else { return None };
                if **m != E::Big("127".into()) { return None }
                let E::Call(g, w) = &**n else { return None };
                if !is_glob(g, "BigInt") || w.len() != 1 { return None }
                let n = self.rewrite(w[0].clone());
                let mut args: Vec<E> = q.into(); args.push(bin("&", n, num(127)));
                Some(self.call_q("$shrq", args))
            }
            E::Bin(op @ ("&" | "|" | "^"), x, y) => {
                let (a, c) = (self.lower_q(x)?, self.lower_q(y)?);
                let (a, c) = (self.tmps(a), self.tmps(c));
                Some([0, 1, 2, 3].map(|i| bits(op, a[i].clone(), c[i].clone())))
            }
            // a value known to be 64-bit, zero-extended
            e if ty(e, &self.f.vars) == Some(false) => { let (l, h) = self.lower_any(e)?; Some([l, h, num(0), num(0)]) }
            // a number made a BigInt: negative stays negative, so the upper limbs repeat its sign
            E::Call(f, _) if is_glob(f, "BigInt") => { let (l, h) = self.lower_any(e)?; let h = self.tmp(h); let s = if h == num(0) { num(0) } else { self.tmp(bin(">>", h.clone(), num(31))) }; Some([l, h, s.clone(), s]) }
            _ => None,
        }
    }
    /// The argument of `asUintN(128, ..)`: operations that may overflow 128 bits.
    fn lower_qw(&mut self, e: &E) -> Option<[E; 4]> {
        match e {
            E::Bin("+", x, y) => {
                let (a, c) = (self.lower_q_any(x)?, self.lower_q_any(y)?);
                let (a, c) = (self.tmps(a), self.tmps(c));
                let mut r: Vec<E> = vec![]; let mut carry = num(0);
                for i in 0..4 {
                    let mut sum = bin("+", u32_(a[i].clone()), u32_(c[i].clone()));
                    if carry != num(0) { sum = bin("+", sum, carry.clone()) }
                    let s = self.tmp(sum);
                    if i < 3 { carry = self.tmp(E::Cond(b(bin(">", s.clone(), num(4294967295u32))), b(num(1)), b(num(0)))) }
                    r.push(bin("|", s, num(0)));
                }
                Some([r[0].clone(), r[1].clone(), r[2].clone(), r[3].clone()])
            }
            E::Bin("*", x, y) => {
                let (a, c) = (self.lower_q_any(x)?, self.lower_q_any(y)?);
                let z = |q: &[E; 4]| q[2] == num(0) && q[3] == num(0);
                if z(&a) && z(&c) { let [a0, a1, _, _] = a; let [c0, c1, _, _] = c; return Some(self.call_q("$mul64q", vec![a0, a1, c0, c1])) }
                let mut args: Vec<E> = a.into(); args.extend(c);
                Some(self.call_q("$mulq", args))
            }
            E::Bin("<<", x, k) => { let k = big_lit(k)?; if !(0..128).contains(&k) { return None } let q = self.lower_q_any(x)?; let q = self.tmps(q); Some(shl_q(q, k as u32)) }
            e => self.lower_q(e),
        }
    }
    fn lower_q_any(&mut self, e: &E) -> Option<[E; 4]> { match e { E::Call(f, a) if is_glob(f, "BigInt.asUintN") && a[0] == E::Num(128.0) => self.lower_qw(&a[1]), e => self.lower_q(e) } }
    fn tmps(&mut self, q: [E; 4]) -> [E; 4] { q.map(|x| self.tmp(x)) }
    /// a runtime helper that leaves its four limbs in `$Q`
    fn call_q(&mut self, f: &str, args: Vec<E>) -> [E; 4] {
        self.out.push(S::Expr(call(f, args)));
        self.last = None;
        [0, 1, 2, 3].map(|i| self.tmp(idx(glob("$Q"), num(i))))
    }
    /// Lowers, or reads the BigInt through the shared buffer.
    fn lower_any(&mut self, e: &E) -> Option<(E, E)> {
        let n = self.out.len();
        if let Some(p) = self.lower(e) { return Some(p) }
        { self.out.truncate(n); self.last = None };
        // only values known to fit in 64 bits may go through the buffer
        match e { E::Mem(..) | E::Idx(..) | E::Var(_) | E::Call(..) => {} E::Bin("%" | "/", ..) => {} _ => return None }
        let x = self.rewrite(e.clone());
        Some(self.from_big(x))
    }
    /// Replaces lowered variables inside an expression that stays as it is.
    /// A part computed only sometimes (an arm, the right side of && or ||), lowered only if that needs no statements of
    /// its own; else BigInt code, each lowered variable rebuilt in place
    fn guarded(&mut self, a: &E) -> E {
        let n = self.out.len();
        let r = self.rewrite(a.clone());
        if self.out.len() == n { return r }
        { self.out.truncate(n); self.last = None }
        let mut a = a.clone();
        a.walk_mut(&mut |x| if let E::Var(v) = x { if let Some((l, h)) = self.map.get(v) { *x = call(if self.f.vars[*v].big < 0 { "$sbig64" } else { "$big64" }, vec![E::Var(*l), E::Var(*h)]) } });
        a
    }
    fn rewrite(&mut self, e: E) -> E {
        if !self.touches(&e) && mixing(&e, &self.f.vars) == 0 { return e }
        match &e {
            E::Arrow(..) => return e,
            // conditional parts must not be computed early: an arm that would need statements of its own (to go through the
            // buffer) stays BigInt code, with each lowered variable rebuilt in place. Computed early, its operands might
            // not be numbers at all (`r instanceof $Err ? acc + r.e : acc ^ r`, where r is an Ok's u64 or an Err).
            E::Cond(c, x, y) => {
                // (as a pair when neither arm needs statements: `lower` checks)
                if let Some(sg) = ty(&e, &self.f.vars) { let n = self.out.len(); if let Some(p) = self.lower(&e) { return self.to_big(p, sg) } { self.out.truncate(n); self.last = None } }
                let c = self.rewrite((**c).clone());
                let (x, y) = (self.guarded(x), self.guarded(y));
                return E::Cond(b(c), b(x), b(y));
            }
            // (so is the right side of && and ||: computed only when the left side says so; its statements, going
            // through the buffer, would run before the test, `at != head && (*item(at)).w > w` reading a field of no
            // struct, torture T22)
            E::Bin(op @ ("&&" | "||"), x, y) => {
                let x = self.rewrite((**x).clone());
                let y = self.guarded(y);
                return E::Bin(op, b(x), b(y));
            }
            E::Call(f, a) if is_glob(f, "Number") => {
                if let E::Call(g, w) = &a[0] {
                    if let (E::Glob(g), E::Num(n)) = (&**g, &w[0]) { if (g == "BigInt.asUintN" || g == "BigInt.asIntN") && *n <= 32.0 {
                        if let Some((l, _)) = self.lower_any(&w[1]) {
                            return match (g.as_str(), *n as u32) { ("BigInt.asUintN", 32) => u32_(l), ("BigInt.asUintN", n) => bin("&", l, num(2f64.powi(n as i32) - 1.0)), (_, 32) => i32_(l), (_, n) => bin(">>", bin("<<", l, num(32 - n)), num(32 - n)) };
                        }
                    } }
                }
            }
            // (compared as pairs only when both sides fit 64 bits with one signedness: `both64`)
            E::Bin(op @ ("===" | "!=="), x, y) if both64(x, y, &self.f.vars).is_some() => {
                if let (Some(a), Some(c)) = (self.lower_any(x), self.lower_any(y)) {
                    let e = if c.0 == num(0) && c.1 == num(0) { bin("===", bits("|", a.0, a.1), num(0)) } else { bin("&&", bin("===", a.0, c.0), bin("===", a.1, c.1)) };
                    return if *op == "===" { e } else { not(e) };
                }
            }
            E::Bin(op @ ("<" | ">" | "<=" | ">="), x, y) if both64(x, y, &self.f.vars).is_some() => {
                let s = both64(x, y, &self.f.vars).unwrap();
                if let (Some(a), Some(c)) = (self.lower_any(x), self.lower_any(y)) {
                    let (al, ah, cl, ch) = (self.tmp(a.0), self.tmp(a.1), self.tmp(c.0), self.tmp(c.1));
                    let w = |e: E| if s { e } else { u32_(e) };
                    let strict = if op.starts_with('<') { "<" } else { ">" };
                    return bin("||", bin(strict, w(ah.clone()), w(ch.clone())), bin("&&", bin("===", ah, ch), E::Bin(op, b(u32_(al)), b(u32_(cl)))));
                }
            }
            _ => {}
        }
        let n = self.out.len();
        if let Some(sg) = ty(&e, &self.f.vars) { if let Some(p) = self.lower(&e) { return self.to_big(p, sg) } { self.out.truncate(n); self.last = None } }
        let mut e = e;
        for k in e.kids_mut() { let x = std::mem::replace(k, E::Undef); *k = self.rewrite(x) }
        e
    }
    fn touches(&self, e: &E) -> bool { let mut t = false; e.walk(&mut |x| if let E::Var(v) = x { if self.map.contains_key(v) { t = true } }); t }
    fn simple(&self, e: &E) -> bool { !self.touches(e) }
}
fn bits(op: &'static str, x: E, y: E) -> E {
    match (op, &x, &y) {
        ("&", E::Num(a), _) | ("&", _, E::Num(a)) if *a == 0.0 => num(0),
        ("&", E::Num(a), o) | ("&", o, E::Num(a)) if *a == -1.0 => o.clone(),
        ("|" | "^", E::Num(a), o) | ("|" | "^", o, E::Num(a)) if *a == 0.0 => o.clone(),
        _ => bin(op, x, y),
    }
}
fn shl(l: E, h: E, n: u32) -> (E, E) {
    match n { 0 => (l, h), 32 => (num(0), l), n if n > 32 => (num(0), bin("<<", l, num(n - 32))),
        n => (bin("<<", l.clone(), num(n)), bin("|", bin("<<", h, num(n)), bin(">>>", l, num(32 - n)))) }
}
fn shr(l: E, h: E, n: u32, signed: bool) -> (E, E) {
    let fill = if signed { bin(">>", h.clone(), num(31)) } else { num(0) };
    let op = if signed { ">>" } else { ">>>" };
    // shifting right by at least one leaves a value that fits in 31 bits
    let s = |e: E| e;
    match n { 0 => (l, h), 32 => (h, fill), n if n > 32 => (s(bin(op, h, num(n - 32))), fill),
        n => (bin("|", bin(">>>", l, num(n)), bin("<<", h.clone(), num(32 - n))), s(bin(op, h, num(n)))) }
}
/// four limbs shifted by a constant (logical)
fn shr_q(q: [E; 4], k: u32) -> [E; 4] {
    let (w, bt) = ((k / 32) as usize, k % 32);
    let at = |i: usize| -> E { if i < 4 { q[i].clone() } else { num(0) } };
    [0, 1, 2, 3].map(|i| { let lo = at(i + w); if bt == 0 { lo } else { let hi = at(i + w + 1); bits("|", bin(">>>", lo, num(bt)), if hi == num(0) { num(0) } else { bin("<<", hi, num(32 - bt)) }) } })
}
fn shl_q(q: [E; 4], k: u32) -> [E; 4] {
    let (w, bt) = ((k / 32) as usize, k % 32);
    let at = |i: isize| -> E { if i >= 0 && i < 4 { q[i as usize].clone() } else { num(0) } };
    [0isize, 1, 2, 3].map(|i| { let hi = at(i - w as isize); if bt == 0 { hi } else { let lo = at(i - w as isize - 1); bits("|", if hi == num(0) { num(0) } else { bin("<<", hi, num(bt)) }, if lo == num(0) { num(0) } else { bin(">>>", lo, num(32 - bt)) }) } })
}
fn rotl(l: E, h: E, n: u32) -> (E, E) {
    match n { 0 => (l, h), 32 => (h, l), n if n > 32 => rotl(h, l, n - 32),
        n => (bin("|", bin("<<", l.clone(), num(n)), bin(">>>", h.clone(), num(32 - n))), bin("|", bin("<<", h, num(n)), bin(">>>", l, num(32 - n)))) }
}

/// Within a block, keeps 64-bit fields in variables, so that each is read and written once.
fn fields_to_vars(f: &mut Func) {
    use std::collections::BTreeMap;
    let big = f.big_fields.clone();
    if big.is_empty() { return }
    for bi in 0..f.blocks.len() {
        let ss = std::mem::take(&mut f.blocks[bi].s);
        let mut out: Vec<S> = vec![];
        // (object, field) -> (variable, must be written back)
        let mut m: BTreeMap<(V, String), (V, bool)> = BTreeMap::new();
        fn flush(m: &mut BTreeMap<(V, String), (V, bool)>, out: &mut Vec<S>) { for ((o, n), (v, d)) in m.iter_mut() { if std::mem::replace(d, false) { out.push(S::Assign(mem(E::Var(*o), n), E::Var(*v))) } } }
        let mut load = |e: &mut E, m: &mut BTreeMap<(V, String), (V, bool)>, out: &mut Vec<S>, vars: &mut Vec<VarInfo>| {
            fn go(e: &mut E, big: &HashMap<String, bool>, m: &mut BTreeMap<(V, String), (V, bool)>, out: &mut Vec<S>, vars: &mut Vec<VarInfo>) {
                if matches!(e, E::Arrow(..) | E::Ref(_)) { return }
                if let E::Mem(o, n) = e { if let (E::Var(o), Some(sg)) = (&**o, big.get(n)) {
                    let k = (*o, n.clone());
                    let v = match m.get(&k) { Some(x) => x.0, None => { vars.push(VarInfo { big: if *sg { -64 } else { 64 }, ..VarInfo::default() }); let v = vars.len() - 1; out.push(S::Assign(E::Var(v), mem(E::Var(*o), n))); m.insert(k, (v, false)); v } };
                    *e = E::Var(v); return;
                } }
                // not into parts that may not be evaluated
                let only_first = matches!(e, E::Cond(..) | E::Bin("&&" | "||", ..));
                for (i, k) in e.kids_mut().into_iter().enumerate() { if i > 0 && only_first { break } go(k, big, m, out, vars) }
            }
            go(e, &big, m, out, vars)
        };
        let mut vars = std::mem::take(&mut f.vars);
        for mut s in ss {
            // pointers to fields and calls may reach the same memory
            let mut danger = false;
            let mut look = |e: &E| { if fx(e).writes { danger = true } e.walk(&mut |x| if let E::Ref(p) = x { if matches!(&**p, E::Mem(_, n) if big.contains_key(n)) { danger = true } } ); };
            match &s { S::Assign(_, e) | S::Expr(e) => look(e), S::Check(c, _) => look(c), _ => danger = true }
            if danger { flush(&mut m, &mut out); m.clear(); out.push(s); continue }
            // the object used whole (`o.$clone()`, passed somewhere): its fields written back first
            {
                let objs: std::collections::HashSet<V> = m.keys().map(|k| k.0).collect();
                let mut whole = false;
                fn uses(e: &E, objs: &std::collections::HashSet<V>, big: &HashMap<String, bool>, whole: &mut bool) {
                    match e {
                        E::Mem(o, n) if matches!(&**o, E::Var(v) if objs.contains(v)) && big.contains_key(n) => {}
                        E::Var(v) if objs.contains(v) => *whole = true,
                        e => for k in e.kids() { uses(k, objs, big, whole) },
                    }
                }
                let target_whole = matches!(&s, S::Assign(E::Mem(o, n), _) if !(matches!(&**o, E::Var(_)) && big.contains_key(n)) && { let mut w = false; uses(o, &objs, &big, &mut w); w });
                for e in match &s { S::Assign(_, e) | S::Expr(e) => vec![e], S::Check(c, m2) => vec![c, m2], _ => vec![] } { uses(e, &objs, &big, &mut whole) }
                if whole || target_whole { flush(&mut m, &mut out); m.clear(); }
            }
            match &mut s {
                S::Assign(E::Mem(o, n), e) if matches!(**o, E::Var(_)) && big.contains_key(n) => {
                    let E::Var(o) = **o else { unreachable!() };
                    load(e, &mut m, &mut out, &mut vars);
                    // another object might be the same one
                    if m.keys().any(|k| k.1 == *n && k.0 != o) { flush(&mut m, &mut out); m.retain(|k, _| k.0 == o) }
                    let v = match m.get(&(o, n.clone())) { Some(x) => x.0, None => { vars.push(VarInfo { big: if big[n] { -64 } else { 64 }, ..VarInfo::default() }); vars.len() - 1 } };
                    out.push(S::Assign(E::Var(v), e.clone()));
                    m.insert((o, n.clone()), (v, true));
                    continue;
                }
                S::Assign(E::Var(x), e) => {
                    load(e, &mut m, &mut out, &mut vars);
                    if m.keys().any(|k| k.0 == *x) { flush(&mut m, &mut out); let x = *x; m.retain(|k, _| k.0 != x) }
                }
                S::Assign(l, e) => {
                    load(e, &mut m, &mut out, &mut vars);
                    // a store somewhere else: could it be one of ours?
                    let safe = match &*l { E::Mem(_, n) => !big.contains_key(n) && n != "$v", E::Idx(..) => true, _ => false };
                    if !safe { flush(&mut m, &mut out); m.clear() }
                }
                S::Expr(e) => load(e, &mut m, &mut out, &mut vars),
                S::Check(c, _) => { flush(&mut m, &mut out); load(c, &mut m, &mut out, &mut vars) }
                _ => {}
            }
            out.push(s);
        }
        flush(&mut m, &mut out);
        f.vars = vars;
        f.blocks[bi].s = out;
    }
}

pub fn pairs(f: &mut Func) -> bool {
    BIG.with(|b| *b.borrow_mut() = f.big_fields.clone());
    // (before deciding: locals the optimizer made from 64-bit fields count as 64-bit)
    infer_big(f);
    let mut n = 0;
    for bl in &f.blocks { for s in &bl.s { match s { S::Assign(_, e) | S::Expr(e) => n += mixing(e, &f.vars), S::Check(c, _) => n += mixing(c, &f.vars), _ => {} } } if let Some(e) = bl.t.expr() { n += mixing(e, &f.vars) } }
    let (muls, mixes) = (n / 1000, n % 1000);
    if mixes == 0 || mixes + muls < 2 { return false }
    fields_to_vars(f);
    infer_big(f);
    let mut bad = vec![false; f.vars.len()];
    let mut scan = |e: &E| e.walk(&mut |x| if let E::Arrow(..) = x { x.walk(&mut |y| if let E::Var(v) = y { bad[*v] = true }) });
    for bl in &f.blocks { for s in &bl.s { match s { S::Assign(l, e) => { scan(l); scan(e) } S::Expr(e) => scan(e), S::Check(c, m) => { scan(c); scan(m) } _ => {} } } if let Some(e) = bl.t.expr() { scan(e) } }
    let vars: Vec<V> = (0..f.vars.len()).filter(|v| f.vars[*v].big.abs() == 64 && !f.vars[*v].cell && !bad[*v] && !f.params.contains(v)).collect();
    let mut p = P { f, map: HashMap::new(), out: vec![], last: None };
    for v in vars { let mut mk = |s: &str| { let n = p.f.vars[v].name.clone().map(|n| format!("{n}{s}")); p.f.vars.push(VarInfo { name: n, weak: true, ..VarInfo::default() }); p.f.vars.len() - 1 }; let (l, h) = (mk("_lo"), mk("_hi")); p.map.insert(v, (l, h)); }
    // parameters arrive as BigInt
    let mut entry = vec![];
    for v in p.f.params.clone() { if p.f.vars[v].big.abs() == 64 && !p.f.vars[v].cell && !bad[v] { let (l, h) = p.from_big(E::Var(v)); entry.append(&mut p.out); let (E::Var(l), E::Var(h)) = (l, h) else { unreachable!() }; p.map.insert(v, (l, h)); } }
    for bi in 0..p.f.blocks.len() {
        let ss = std::mem::take(&mut p.f.blocks[bi].s);
        p.last = None;
        let mut out = if bi == 0 { std::mem::take(&mut entry) } else { vec![] };
        for s in ss {
            p.out = vec![];
            match s {
                S::Assign(E::Var(v), e) if p.map.contains_key(&v) => {
                    let (lo, hi) = p.map[&v];
                    let (l, h) = match p.lower_any(&e) { Some(x) => x, None => { p.out.clear(); p.last = None; let x = p.rewrite(e.clone()); p.from_big(x) } };
                    // both halves are computed before either is stored
                    let clash = l.count(lo) + l.count(hi) + h.count(lo) + h.count(hi) > 0;
                    let (l, h) = if clash { (p.tmp(l), p.tmp(h)) } else { (l, h) };
                    let (l, h) = if clash && (matches!(l, E::Var(x) if x == hi) || matches!(h, E::Var(x) if x == lo)) { p.f.vars.push(VarInfo::default()); let t = p.f.vars.len() - 1; p.out.push(S::Assign(E::Var(t), l)); (E::Var(t), h) } else { (l, h) };
                    p.last = None;
                    p.out.push(S::Assign(E::Var(hi), h));
                    p.out.push(S::Assign(E::Var(lo), l));
                }
                S::Assign(E::Var(v), e) => { let x = p.rewrite(e); p.out.push(S::Assign(E::Var(v), x)) }
                S::Assign(mut l, e) => { for k in l.kids_mut() { let x = std::mem::replace(k, E::Undef); *k = p.rewrite(x) } let x = p.rewrite(e); p.out.push(S::Assign(l, x)) }
                S::Expr(e) => { let x = p.rewrite(e); p.out.push(S::Expr(x)) }
                S::Check(c, m) => { let c = p.rewrite(c); let m = p.rewrite(m); p.out.push(S::Check(c, m)) }
                s => p.out.push(s),
            }
            out.append(&mut p.out);
        }
        let mut t = std::mem::replace(&mut p.f.blocks[bi].t, T::Unreachable);
        if let Some(e) = t.expr_mut() { let x = std::mem::replace(e, E::Undef); *e = p.rewrite(x) }
        if let T::Switch(e, cs, _) = &mut t { if cs.iter().any(|c| matches!(c.0, E::Big(_))) { let _ = e; } }
        out.append(&mut p.out);
        p.f.blocks[bi].s = out;
        p.f.blocks[bi].t = t;
    }
    true
}

/// Locals with no type that only ever hold 64-bit values (a struct field the optimizer made a variable): 64-bit too, so
/// they become halves like the rest. Every assignment must be a 64-bit expression or a literal that fits.
fn infer_big(f: &mut Func) {
    let fits = |e: &E| big_lit(e).is_some_and(|k| (-(1i128 << 63)..(1i128 << 64)).contains(&k));
    for _ in 0..4 {
        let mut st: Vec<(bool, Option<bool>, bool)> = vec![(true, None, false); f.vars.len()]; // (ok, signed, any typed def)
        for bl in &f.blocks { for s in &bl.s {
            let S::Assign(E::Var(v), e) = s else { continue };
            let v = *v;
            if f.vars[v].big != 0 || !st[v].0 { continue }
            // (an Option of a nonzero u64 is null or the value: never a plain 64-bit local)
            let nullish = { let mut n = false; e.walk(&mut |x| if matches!(x, E::Null | E::Undef) { n = true }); n };
            match if nullish { None } else { ty(e, &f.vars) } {
                Some(sg) => { if st[v].2 && st[v].1 != Some(sg) { st[v].0 = false } st[v].1 = Some(sg); st[v].2 = true }
                None if fits(e) => {}
                None => st[v].0 = false,
            }
        } }
        let mut ch = false;
        for v in 0..f.vars.len() { if f.vars[v].big == 0 && st[v].0 && st[v].2 && !f.params.contains(&v) && !f.vars[v].cell { f.vars[v].big = if st[v].1 == Some(true) { -64 } else { 64 }; ch = true } }
        if !ch { break }
    }
}
