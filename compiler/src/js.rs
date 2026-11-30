//! JavaScript expressions, statements and printing.
pub type V = usize;

/// Equality of literals as JS's `===` sees them (0 === -0); a labelled tag equals the plain number.
pub fn lit_eq(a: &E, c: &E) -> bool { match (a, c) { (E::Tag(x, _), E::Num(y)) | (E::Num(y), E::Tag(x, _)) | (E::Tag(x, _), E::Tag(y, _)) | (E::Num(x), E::Num(y)) => x == y, _ => a == c } }
#[derive(Clone, Debug)]
pub enum E {
    Num(f64), Tag(f64, String), Big(String), Str(String), Bool(bool), Null, Undef,
    Var(V), Glob(String),
    Mem(Box<E>, String), Idx(Box<E>, Box<E>),
    Call(Box<E>, Vec<E>), New(String, Vec<E>),
    Bin(&'static str, Box<E>, Box<E>), Un(&'static str, Box<E>),
    Cond(Box<E>, Box<E>, Box<E>),
    Arr(Vec<E>), Obj(Vec<(String, E)>),
    /// A pointer to a place. `Mem(Ref(p), "$v")` simplifies to `p`.
    Ref(Box<E>),
    Tmpl(Vec<Part>),
    /// `format_args!`: literal pieces and placeholders, plus the argument array expression.
    Fmt(Vec<Piece>, Box<E>),
    /// One argument of `format_args!` whose text can be computed directly.
    FmtNow(FmtKind, Box<E>),
    /// A `fmt::rt::Argument`: how to print it directly (if simple), the value, the formatting function.
    FmtArg(Option<FmtKind>, Box<E>, Box<E>),
    /// `(params) => { body; return result }`. The statements are straight-line; their variables belong to the arrow.
    Arrow(Vec<V>, Vec<S>, Option<Box<E>>),
    /// JS text with expressions in the gaps.
    Inline(Vec<Part>),
}
/// Two expressions are the same when they print the same: numbers compare by their bits, so `-0` is not `0` (a block
/// returning one must not be merged with a block returning the other) and a NaN is itself. JS's `===` is `lit_eq`.
impl PartialEq for E {
    fn eq(&self, o: &E) -> bool {
        use E::*;
        match (self, o) {
            (Num(a), Num(b)) => a.to_bits() == b.to_bits(),
            (Tag(a, s), Tag(b, t)) => a.to_bits() == b.to_bits() && s == t,
            (Big(a), Big(b)) | (Str(a), Str(b)) | (Glob(a), Glob(b)) => a == b,
            (Bool(a), Bool(b)) => a == b,
            (Null, Null) | (Undef, Undef) => true,
            (Var(a), Var(b)) => a == b,
            (Mem(a, s), Mem(b, t)) => s == t && a == b,
            (Idx(a, x), Idx(b, y)) => a == b && x == y,
            (Un(p, a), Un(q, b)) => p == q && a == b,
            (Call(f, a), Call(g, b)) => f == g && a == b,
            (New(c, a), New(d, b)) => c == d && a == b,
            (Bin(p, a, x), Bin(q, b, y)) => p == q && a == b && x == y,
            (Cond(c, a, x), Cond(d, b, y)) => c == d && a == b && x == y,
            (Arr(a), Arr(b)) => a == b,
            (Obj(a), Obj(b)) => a == b,
            (Ref(a), Ref(b)) => a == b,
            (Tmpl(a), Tmpl(b)) | (Inline(a), Inline(b)) => a == b,
            (Fmt(p, a), Fmt(q, b)) => p == q && a == b,
            (FmtNow(k, a), FmtNow(l, b)) => k == l && a == b,
            (FmtArg(k, a, x), FmtArg(l, b, y)) => k == l && a == b && x == y,
            (Arrow(p, s, r), Arrow(q, t, u)) => p == q && s == t && r == u,
            _ => false,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Part { Lit(String), Ex(E) }
#[derive(Clone, Debug, PartialEq)]
pub enum Piece { Lit(String), Arg { index: usize, spec: Option<String> } }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FmtKind { Plain, Str, Char, F64, F32 }

#[derive(Clone, Debug, PartialEq)]
pub enum S {
    Assign(E, E),
    Expr(E),
    /// A check that can only throw.
    Check(E, E),
    If(E, Vec<S>, Vec<S>),
    Loop(usize, Vec<S>),
    While(usize, E, Vec<S>),
    DoWhile(usize, Vec<S>, E),
    For(usize, Option<Box<S>>, E, Vec<S>, Vec<S>),
    ForOf(usize, V, E, Vec<S>),
    Block(usize, Vec<S>),
    Switch(E, Vec<(Vec<E>, Vec<S>)>, Option<Vec<S>>),
    Break(usize), Continue(usize),
    Return(Option<E>),
    Unreachable,
    Let(Vec<V>, Option<E>, bool),
}

#[derive(Clone, Debug)]
pub enum T { Goto(usize), If(E, usize, usize), Switch(E, Vec<(E, usize)>, Option<usize>), Return(Option<E>), Unreachable }
impl T {
    pub fn succ(&self) -> Vec<usize> {
        match self {
            T::Goto(b) => vec![*b],
            T::If(_, a, b) => vec![*a, *b],
            T::Switch(_, c, d) => c.iter().map(|x| x.1).chain(d.iter().copied()).collect(),
            _ => vec![],
        }
    }
    pub fn map_succ(&mut self, f: &mut dyn FnMut(usize) -> usize) {
        match self {
            T::Goto(b) => *b = f(*b),
            T::If(_, a, b) => { *a = f(*a); *b = f(*b) }
            T::Switch(_, c, d) => { for x in c { x.1 = f(x.1) } if let Some(d) = d { *d = f(*d) } }
            _ => {}
        }
    }
    pub fn expr(&self) -> Option<&E> { match self { T::If(e, ..) | T::Switch(e, ..) | T::Return(Some(e)) => Some(e), _ => None } }
    pub fn expr_mut(&mut self) -> Option<&mut E> { match self { T::If(e, ..) | T::Switch(e, ..) | T::Return(Some(e)) => Some(e), _ => None } }
}
#[derive(Clone, Debug)]
pub struct Blk { pub s: Vec<S>, pub t: T }
#[derive(Clone, Debug, Default)]
pub struct VarInfo { pub name: Option<String>, pub cell: bool, pub weak: bool, pub slice: bool, /** 64 or 128 for a BigInt, negative if signed */ pub big: i16 }
pub struct Func { /** fields that are 64-bit in every class that has them; true if signed */ pub big_fields: std::collections::HashMap<String, bool>, pub tags: std::collections::HashMap<String, E>, pub fields: std::collections::HashMap<String, Vec<String>>, pub name: String, pub params: Vec<V>, pub vars: Vec<VarInfo>, pub blocks: Vec<Blk>, pub comment: String, /** printed as `async function` (#[js::async_fn]) */ pub is_async: bool }

pub fn b(e: E) -> Box<E> { Box::new(e) }
/// `await x`, from `.await` inside `#[js::async_fn]`: a call to `$await`, opaque to every pass, printed as `await`
pub fn is_await(e: &E) -> bool { matches!(e, E::Call(f, _) if matches!(&**f, E::Glob(g) if g == "$await")) }
pub fn num(n: impl Into<f64>) -> E { E::Num(n.into()) }
pub fn glob(s: &str) -> E { E::Glob(s.to_string()) }
pub fn call(f: &str, a: Vec<E>) -> E { E::Call(b(glob(f)), a) }
pub fn mcall(o: E, f: &str, a: Vec<E>) -> E { E::Call(b(E::Mem(b(o), f.to_string())), a) }
pub fn mem(o: E, f: &str) -> E { E::Mem(b(o), f.to_string()) }
pub fn idx(o: E, i: E) -> E { E::Idx(b(o), b(i)) }
pub fn bin(op: &'static str, x: E, y: E) -> E { E::Bin(op, b(x), b(y)) }
pub fn not(e: E) -> E {
    match e {
        E::Un("!", x) => *x,
        E::Bool(v) => E::Bool(!v),
        E::Bin("===", x, y) => E::Bin("!==", x, y),
        E::Bin("!==", x, y) => E::Bin("===", x, y),
        E::Bin("<", x, y) => E::Bin(">=", x, y), E::Bin(">=", x, y) => E::Bin("<", x, y),
        E::Bin(">", x, y) => E::Bin("<=", x, y), E::Bin("<=", x, y) => E::Bin(">", x, y),
        // !(a || !b)  is  !a && b  when a side turns without a `!`
        E::Bin(op @ ("&&" | "||"), x, y) if !labels() && (turns(&x) || turns(&y)) => E::Bin(if op == "&&" { "||" } else { "&&" }, b(not(*x)), b(not(*y))),
        e => E::Un("!", b(e)),
    }
}
/// `not` of it needs no `!`
fn turns(e: &E) -> bool {
    match e { E::Un("!", _) | E::Bool(_) => true, E::Bin(op, x, y) => matches!(*op, "===" | "!==" | "<" | ">" | "<=" | ">=") || matches!(*op, "&&" | "||") && turns(x) && turns(y), _ => false }
}
/// `p.$v`
pub fn deref(p: E) -> E { match p { E::Ref(x) => *x, p => mem(p, "$v") } }

impl E {
    pub fn kids(&self) -> Vec<&E> {
        match self {
            E::Mem(x, _) | E::Un(_, x) | E::Ref(x) | E::FmtNow(_, x) => vec![x],
            E::Idx(x, y) | E::Bin(_, x, y) | E::FmtArg(_, x, y) => vec![x, y],
            E::Call(f, a) => std::iter::once(&**f).chain(a.iter()).collect(),
            E::New(_, a) | E::Arr(a) => a.iter().collect(),
            E::Cond(x, y, z) => vec![x, y, z],
            E::Obj(f) => f.iter().map(|x| &x.1).collect(),
            E::Tmpl(p) => p.iter().filter_map(|x| match x { Part::Ex(e) => Some(e), _ => None }).collect(),
            E::Fmt(_, x) => vec![x],
            E::Inline(p) => p.iter().filter_map(|x| match x { Part::Ex(e) => Some(e), _ => None }).collect(),
            E::Arrow(_, b, r) => b.iter().flat_map(|s| arrow_exprs(s)).chain(r.iter().map(|x| &**x)).collect(),
            _ => vec![],
        }
    }
    pub fn kids_mut(&mut self) -> Vec<&mut E> {
        match self {
            E::Mem(x, _) | E::Un(_, x) | E::Ref(x) | E::FmtNow(_, x) => vec![x],
            E::Idx(x, y) | E::Bin(_, x, y) | E::FmtArg(_, x, y) => vec![x, y],
            E::Call(f, a) => std::iter::once(&mut **f).chain(a.iter_mut()).collect(),
            E::New(_, a) | E::Arr(a) => a.iter_mut().collect(),
            E::Cond(x, y, z) => vec![x, y, z],
            E::Obj(f) => f.iter_mut().map(|x| &mut x.1).collect(),
            E::Tmpl(p) => p.iter_mut().filter_map(|x| match x { Part::Ex(e) => Some(e), _ => None }).collect(),
            E::Fmt(_, x) => vec![x],
            E::Inline(p) => p.iter_mut().filter_map(|x| match x { Part::Ex(e) => Some(e), _ => None }).collect(),
            E::Arrow(_, b, r) => b.iter_mut().flat_map(|s| arrow_exprs_mut(s)).chain(r.iter_mut().map(|x| &mut **x)).collect(),
            _ => vec![],
        }
    }
    pub fn walk(&self, f: &mut dyn FnMut(&E)) { f(self); for k in self.kids() { k.walk(f) } }
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut E)) { for k in self.kids_mut() { k.walk_mut(f) } f(self) }
    pub fn count(&self, v: V) -> usize { let mut n = 0; self.walk(&mut |e| if *e == E::Var(v) { n += 1 }); n }
    pub fn has_arrow(&self) -> bool { let mut h = false; self.walk(&mut |x| if matches!(x, E::Arrow(..)) { h = true }); h }
    pub fn is_lit(&self) -> bool { matches!(self, E::Num(_) | E::Tag(..) | E::Big(_) | E::Str(_) | E::Bool(_) | E::Null | E::Undef) }
}

/// Runtime functions that neither write nor depend on mutable memory.
fn pure_fn(e: &E) -> bool {
    match e {
        // JS's own `BigInt(..)`, `BigInt.asUintN`, `Number(..)`: not a Rust type that happens to be called `BigInt` (num-bigint's
        // methods are `BigInt$..`, and they have effects)
        E::Glob(g) => g.starts_with("Math.") || g == "BigInt" || g.starts_with("BigInt.") || g == "Number" || g.starts_with("Number.") || matches!(g.as_str(),
            "$s" | "$f2i32" | "$f2u32" | "$f2i" | "$f2big" | "$char" | "$fl" | "$f32s" | "$popcnt" | "$ctz" | "$obj" | "$owner" | "$bytes8" | "$u128" | "$u128of" | "$mulhi" | "$rotlBig" | "$rotrBig" | "$ctzBig" | "$clzBig" | "$popcntBig" | "$pun" | "$unNiche" | "$arrLayout" | "$first" | "$field" | "$container" | "$owned" | "$string" | "$stringFrom" | "$text" | "$tail" | "$cap" | "$psub" | "$arr" | "$arrPtr" | "$arrSlice" | "$readRaw" | "$u64f" | "$u32f" | "$structsToBytes" | "$bytesToStructs" | "$nicheOut" | "$nicheIn" | "$structAt" | "$unionOfStruct" | "$flatRows" | "$reshape" | "$rows" | "$inField" | "$ptrArr" | "$pcast" | "$fixed" | "$fma" | "$fma32" | "$slice" | "$vecFrom" | "$round" | "$mulx" | "$toI32" | "$toU32" | "$addr" | "$sliceIter" | "$rotl" | "$rotr" | "$cmp" | "$str" | "$peq" | "$padd" | "$raw" | "$layout" | "$bytesOf" | "$one" | "$oneOf" | "$oneMut" | "$cat" | "$fromExposed" | "$unionOf" | "$bswap" | "$bswapBig" | "$bitrev" | "$bitrevBig" | "$readNum" | "$readAt" | "$splat64" | "$fromBytes" | "$at" | "$big2f32" | "$addrLow" | "$isErr" | "$isDyn" | "$err" | "$errD" | "$fnDyn" | "$asFn" | "$tidEq" | "$dynTailFn"),
        _ => false,
    }
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Fx { pub reads: bool, pub writes: bool, pub throws: bool }
impl Fx {
    pub fn or(self, o: Fx) -> Fx { Fx { reads: self.reads | o.reads, writes: self.writes | o.writes, throws: self.throws | o.throws } }
    pub fn pure(self) -> bool { !self.reads && !self.writes && !self.throws }
}
thread_local! {
    /// Global names that are statics: unlike namespaces, classes and constants, their contents change
    pub static STATICS: std::cell::RefCell<std::collections::HashSet<String>> = Default::default();
}
fn is_static(g: &str) -> bool { STATICS.with(|s| s.borrow().contains(g)) }
fn fx_node(e: &E) -> Fx {
    match e {
        E::Mem(o, _) if matches!(&**o, E::Glob(g) if !is_static(g)) => Fx::default(),
        E::Mem(..) | E::Idx(..) => Fx { reads: true, ..Fx::default() },
        E::Call(f, _) if pure_fn(f) => if matches!(&**f, E::Glob(g) if g == "$str" || g == "$tail" || g == "$dynTailFn" || g == "$tidEq" || g == "$owned" || g == "$readNum" || g == "$readAt" || g == "$load64" || g == "$fromBytes" || g == "$at") { Fx { reads: true, ..Fx::default() } } else { Fx::default() },
        E::Call(f, _) if matches!(&**f, E::Mem(o, m) if matches!(m.as_str(), "slice" | "subarray" | "of" | "iter" | "$clone") || (m == "fill" && matches!(**o, E::New(..)))) => Fx { reads: true, ..Fx::default() },
        // an enum constructor (`Result.Ok(x)`): a class name, then a variant; not a call through a constant (`CONST7.drop(..)`)
        E::Call(f, _) if variant_key(f).is_some_and(|k| is_ctor_key(&k)) => Fx::default(),
        E::Call(..) => Fx { reads: true, writes: true, throws: true },
        E::FmtNow(FmtKind::Str, _) => Fx { reads: true, ..Fx::default() },
        _ => Fx::default(),
    }
}
/// a statement's expression that is a source map's marker
pub fn is_marker_e(e: &E) -> bool { matches!(e, E::Inline(p) if is_marker(p)) }
/// a source map's marker (cg.rs `mark`): only the comment `/*@@n*/`
pub fn is_marker(p: &[Part]) -> bool { matches!(p, [Part::Lit(t)] if t.starts_with("/*@@") && t.ends_with("*/")) }
fn is_ctor_key(k: &str) -> bool {
    let Some((c, v)) = k.split_once('.') else { return false };
    !c.starts_with('$') && c.chars().any(|x| x.is_ascii_lowercase()) && c.starts_with(|x: char| x.is_ascii_uppercase()) && v.starts_with(|x: char| x.is_ascii_uppercase())
}
pub fn fx(e: &E) -> Fx {
    match e {
        E::Arrow(..) => Fx::default(),
        // (a source map's marker, `/*@@n*/`: a comment, which does nothing, so values move past it)
        E::Inline(p) if is_marker(p) => Fx::default(),
        E::Inline(_) => Fx { reads: true, writes: true, throws: true },
        E::Ref(p) => p.kids().iter().fold(Fx::default(), |a, k| a.or(fx(k))), // creating a pointer does not read the place
        _ => e.kids().iter().fold(fx_node(e), |a, k| a.or(fx(k))),
    }
}
pub fn sfx(s: &S) -> Fx {
    match s {
        S::Assign(E::Var(_), e) => fx(e),
        S::Assign(l, e) => l.kids().iter().fold(fx(e), |a, k| a.or(fx(k))).or(Fx { writes: true, ..Fx::default() }),
        S::Expr(e) => fx(e),
        S::Check(c, m) => fx(c).or(Fx { throws: true, reads: fx(m).reads, writes: false }),
        _ => Fx { reads: true, writes: true, throws: true },
    }
}
fn arrow_exprs(s: &S) -> Vec<&E> { match s { S::Let(_, Some(e), _) => vec![e], s => sexprs(s) } }
fn arrow_exprs_mut(s: &mut S) -> Vec<&mut E> { match s { S::Let(_, Some(e), _) => vec![e], s => sexprs_mut(s) } }
fn sexprs(s: &S) -> Vec<&E> { match s { S::Assign(l, e) => vec![l, e], S::Expr(e) => vec![e], S::Check(c, m) => vec![c, m], _ => vec![] } }
fn sexprs_mut(s: &mut S) -> Vec<&mut E> { match s { S::Assign(l, e) => vec![l, e], S::Expr(e) => vec![e], S::Check(c, m) => vec![c, m], _ => vec![] } }
/// Uses of v in s, not counting `v = ...` itself.
pub fn suses(s: &S, v: V) -> usize {
    match s { S::Assign(E::Var(_), e) => e.count(v), _ => sexprs(s).iter().map(|e| e.count(v)).sum() }
}
fn sdef(s: &S) -> Option<V> { if let S::Assign(E::Var(v), _) = s { Some(*v) } else { None } }

/// Simplifies one node whose children are already simple.
pub fn simp(e: &mut E) {
    let new = match e {
        E::Mem(p, f) if f == "$v" => match &**p { E::Ref(x) => Some((**x).clone()), E::Call(g, a) if **g == glob("$padd") && (a.len() == 2 || a.len() == 3) => Some(call("$at", a.clone())), E::New(c, a) if (c == "Cell" || c == "Copied") && a.len() == 1 => Some(a[0].clone()), E::Call(g, a) if **g == glob("$pcast") && a.len() == 4 && a[1] == glob("$D.Uint32Array") && a[3] == glob("$D.Uint8Array") => Some(call("$load32", vec![a[0].clone()])), E::Call(g, a) if **g == glob("$pcast") && a.len() == 4 && a[1] == glob("$D.BigUint64Array") && a[3] == glob("$D.Uint8Array") => Some(call("$load64", vec![a[0].clone()])), _ => None },
        E::Ref(x) => match &**x { E::Mem(p, f) if f == "$v" => Some((**p).clone()), _ => None },
        // an Err just made: its value, and that it is one
        E::Mem(p, f) if f == "e" && matches!(&**p, E::Call(g, a) if (**g == glob("$err") || **g == glob("$errD")) && a.len() == 1) => { let E::Call(_, a) = &**p else { unreachable!() }; Some(a[0].clone()) }
        E::Call(g, a) if **g == glob("$isErr") && a.len() == 1 && matches!(&a[0], E::Call(h, _) if **h == glob("$err") || **h == glob("$errD")) => Some(E::Bool(true)),
        E::Un("!", x) => match &**x { E::Bool(_) | E::Un("!", _) | E::Bin("===" | "!==" | "<" | ">" | "<=" | ">=", ..) => Some(not((**x).clone())), _ => None },
        // (a variant without a value, tested for: rep.rs EnumAny)
        E::Un("typeof", x) => match &**x { E::Num(_) | E::Tag(..) => Some(E::Str("number".into())), E::Bool(_) => Some(E::Str("boolean".into())), E::Big(_) => Some(E::Str("bigint".into())), E::Null => Some(E::Str("object".into())), E::Str(_) => Some(E::Str("string".into())), E::Undef => Some(E::Str("undefined".into())), _ => None },
        E::Cond(c, x, y) => match (&**c, &**x, &**y) {
            (E::Bool(true), x, _) => Some(x.clone()),
            (E::Bool(false), _, y) => Some(y.clone()),
            (c, E::Bool(true), E::Bool(false)) if is_bool(c) => Some(c.clone()),
            (c, E::Bool(false), E::Bool(true)) => Some(not(c.clone())),
            (c, x, E::Bool(false)) if is_bool(c) && is_bool(x) => Some(bin("&&", c.clone(), x.clone())),
            (c, E::Bool(true), y) if is_bool(c) && is_bool(y) => Some(bin("||", c.clone(), y.clone())),
            (c, E::Bool(false), y) if is_bool(y) => Some(bin("&&", not(c.clone()), y.clone())),
            (c, x, E::Bool(true)) if is_bool(x) => Some(bin("||", not(c.clone()), x.clone())),
            (E::Un("!", c), x, y) => Some(E::Cond(c.clone(), b(y.clone()), b(x.clone()))),
            (_, x, y) if x == y && fx(c).pure() => Some(x.clone()),
            (E::Bin("===", v, n), E::Null, y) if **n == E::Null && **v == *y => Some(y.clone()),
            (E::Bin("!==", v, n), x, E::Null) if **n == E::Null && **v == *x => Some(x.clone()),
            _ => None,
        },
        E::Bin(op, x, y) => match (*op, &**x, &**y) {
            // BigInt arithmetic on literals (SipHash's `0n ^ K`, `(8n & 255n) << 56n`), where it fits in i128
            (op @ ("^" | "|" | "&" | "+" | "-" | "*" | "<<" | ">>"), E::Big(a), E::Big(c)) => {
                let (Ok(a), Ok(c)) = (a.parse::<i128>(), c.parse::<i128>()) else { return };
                let r = match op { "^" => Some(a ^ c), "|" => Some(a | c), "&" => Some(a & c), "+" => a.checked_add(c), "-" => a.checked_sub(c), "*" => a.checked_mul(c),
                    "<<" => if (0..100).contains(&c) && a.checked_shl(c as u32).is_some_and(|r| r >> c == a) { Some(a << c) } else { None },
                    _ => if (0..127).contains(&c) { Some(a >> c) } else { None } };
                r.map(|r| E::Big(r.to_string()))
            }
            // two literals (`null !== null`, left by `as_statically_known_str`)
            ("===" | "!==", a, c) if a.is_lit() && c.is_lit() => Some(E::Bool(lit_eq(a, c) == (*op == "==="))),
            ("===" | "!==", E::Cond(c, p, q), k) if p.is_lit() && q.is_lit() && k.is_lit() && !lit_eq(p, q) => {
                let (a, d) = (lit_eq(p, k), lit_eq(q, k));
                let r = match (a, d) { (true, false) => (**c).clone(), (false, true) => not((**c).clone()), _ => E::Bool(false) };
                Some(if *op == "===" { r } else { not(r) })
            }
            // a chain of them (an enum's discriminant, rep.rs EnumAny): the tests that lead to `k`
            ("===" | "!==", E::Cond(..), k) if k.is_lit() => cond_is(x, k).map(|r| if *op == "===" { r } else { not(r) }),
            ("===", E::Tag(p, _), E::Tag(q, _) | E::Num(q)) | ("===", E::Num(p), E::Tag(q, _)) => Some(E::Bool(p == q)),
            ("!==", E::Tag(p, _), E::Tag(q, _) | E::Num(q)) | ("!==", E::Num(p), E::Tag(q, _)) => Some(E::Bool(p != q)),
            ("===", E::Num(p), E::Num(q)) => Some(E::Bool(p == q)),
            ("!==", E::Num(p), E::Num(q)) => Some(E::Bool(p != q)),
            ("<", E::Num(p), E::Num(q)) => Some(E::Bool(p < q)),
            (">", E::Num(p), E::Num(q)) => Some(E::Bool(p > q)),
            ("<=", E::Num(p), E::Num(q)) => Some(E::Bool(p <= q)),
            (">=", E::Num(p), E::Num(q)) => Some(E::Bool(p >= q)),
            ("===", p, E::Bool(true)) if is_bool(p) => Some(p.clone()),
            ("===", p, E::Bool(false)) if is_bool(p) => Some(not(p.clone())),
            ("!==", p, E::Bool(false)) if is_bool(p) => Some(p.clone()),
            ("&&", E::Bool(true), y) => Some(y.clone()),
            ("&&", l, r) if implies(r, l) && !fx(l).writes => Some(r.clone()),
            ("||", E::Bool(false), y) => Some(y.clone()),
            ("&&", E::Bool(false), _) => Some(E::Bool(false)),
            ("||", E::Bool(true), _) => Some(E::Bool(true)),
            ("+" , E::Num(p), E::Num(q)) if p.fract() == 0.0 && q.fract() == 0.0 => Some(E::Num(p + q)),
            ("-" , E::Num(p), E::Num(q)) if p.fract() == 0.0 && q.fract() == 0.0 => Some(E::Num(p - q)),
            // `x - 0` is x for any number; `x + 0` is not when x may be a float -0 (`-0 + 0` is `+0`, which
            // ordered-float relies on), so only for values known to be 32-bit integers
            ("-", x, E::Num(q)) if *q == 0.0 && !q.is_sign_negative() && is_int(x) => Some(x.clone()),
            ("+", x, E::Num(q)) if *q == 0.0 && !q.is_sign_negative() && (is_u32(x) || is_i32(x)) => Some(x.clone()),
            ("+", E::Num(q), y) if *q == 0.0 && !q.is_sign_negative() && (is_u32(y) || is_i32(y)) => Some(y.clone()),
            (">>>", E::Num(p), E::Num(z)) if *z == 0.0 && *p >= 0.0 && p.fract() == 0.0 && *p <= 4294967295.0 => Some(E::Num(*p)),
            ("&", E::Big(x), E::Big(y)) if y == "63" || y == "127" => match (x.parse::<u64>(), y.parse::<u64>()) { (Ok(x), Ok(y)) => Some(E::Big((x & y).to_string())), _ => None },
            ("|", E::Num(p), E::Num(z)) if *z == 0.0 && p.fract() == 0.0 && p.abs() <= 2147483647.0 => Some(E::Num(*p)),
            (">>>", E::Bin("/", x, d), E::Num(z)) if *z == 0.0 && matches!(**d, E::Num(n) if n >= 1.0 && n <= 1073741824.0 && (n as u32 as f64) == n && (n as u32).is_power_of_two()) => { let E::Num(n) = **d else { unreachable!() }; Some(E::Bin(">>>", x.clone(), b(num((n as u32).trailing_zeros())))) }
            (">>>", x, E::Num(z)) if *z == 0.0 && is_u32(x) => Some(x.clone()),
            ("|", x, E::Num(z)) if *z == 0.0 && is_i32(x) => Some(x.clone()),
            // the low bits of an address (alignment): from the pointer's offset, without placing its object
            ("&", E::Call(g, a), E::Num(k)) if (**g == glob("$addrOf") || **g == glob("$exposeAddr")) && (1..=3).contains(&a.len()) && *k >= 0.0 && *k < 16.0 && k.fract() == 0.0 => Some(bin("&", call("$addrLow", a.clone()), num(*k))),
            ("%", E::Call(g, a), E::Num(k)) if (**g == glob("$addrOf") || **g == glob("$exposeAddr")) && (1..=3).contains(&a.len()) && [1.0, 2.0, 4.0, 8.0, 16.0].contains(k) => Some(bin("&", call("$addrLow", a.clone()), num(*k - 1.0))),
            _ => None,
        },
        E::Call(f, a) => match (&**f, a.as_slice()) {
            (E::Glob(g), [x]) if g == "$str" => match x { E::Call(h, s) if **h == glob("$s") || **h == glob("$string") => Some(s[0].clone()), E::New(c, s) if c == "Text" => Some(s[0].clone()), _ => None },
            (E::Glob(g), [E::Call(h, a), t]) if g == "$bits" && *t == glob("Uint8Array") && a.len() == 1 && matches!(&**h, E::Mem(c, m) if m == "of" && (**c == glob("BigUint64Array") || **c == glob("BigInt64Array"))) => Some(call("$bytes8", vec![a[0].clone()])),
            // [x; 8] read as a u64
            (E::Glob(g), [k, t]) if g == "$readNum" && *t == glob("BigUint64Array") && fill_n(k, 8.0).is_some() => fill_n(k, 8.0).map(|x| call("$splat64", vec![x])),
            // [x; 4] read as a u32
            (E::Glob(g), [k, t]) if g == "$readNum" && *t == glob("Uint32Array") && fill4(k).is_some() => fill4(k).map(|x| match x { E::Num(n) if n >= 0.0 && n < 256.0 => E::Num(n * 16843009.0), x => bin(">>>", call("Math.imul", vec![x, num(16843009)]), num(0)) }),
            // a union field's numbers, copied out: without a view onto the union's buffer
            (E::Mem(o, m), []) if m == "slice" && matches!(&**o, E::New(c, a) if c.ends_with("Array") && a.len() == 3 && matches!((&a[0], &a[1], &a[2]), (E::Mem(x, f1), E::Mem(y, f2), E::Num(_)) if f1 == "buffer" && f2 == "byteOffset" && x == y && fx(x).pure())) => {
                let E::New(c, a) = &**o else { unreachable!() }; let E::Mem(x, _) = &a[0] else { unreachable!() };
                Some(call("$fromBytes", vec![(**x).clone(), glob(c), a[2].clone()]))
            }
            // a copy of a fresh copy is the fresh copy
            (E::Mem(o, m), []) if m == "slice" && matches!(&**o, E::Call(h, k) if k.is_empty() && matches!(&**h, E::Mem(_, n) if n == "slice")) => Some((**o).clone()),
            // a union written and read as the same field ([T; m] filling all n bytes): a copy of the array
            (E::Glob(g), [E::Call(h, a), t, E::Num(m)]) if g == "$fromBytes" && **h == glob("$unionOf") && a.len() == 3 && a[1] == *t && *m >= 2.0 && matches!((&a[0], t), (E::Num(n), E::Glob(c)) if *n == *m * t_bytes(c) && t_bytes(c) > 0.0) => Some(mcall(a[2].clone(), "slice", vec![])),
            // a union built from a fresh array and read back as that same array
            (E::Glob(g), [E::Call(h, a), t, E::Num(m)]) if g == "$fromBytes" && **h == glob("$unionOf") && a.len() == 3 && a[1] == *t && matches!(&a[2], E::Call(o, k) if k.len() as f64 == *m && matches!(&**o, E::Mem(c, f) if f == "of" && **c == *t)) => Some(a[2].clone()),
            // a number's bytes copied into a byte array: one write
            (E::Glob(g), [src, dst, E::Num(n)]) if g == "$copy" && number_bytes(src).is_some_and(|(t, _)| t_bytes(&t) == *n) && elem_parts(dst).is_some() => {
                let (t, x) = number_bytes(src).unwrap(); let (b, o) = elem_parts(dst).unwrap();
                let w = t_bytes(&t) * 8.0;
                Some(match &x { E::Call(h, a) if a.len() == 2 && a[1] == E::Num(w) && (**h == glob("$bswap") && w <= 32.0 || **h == glob("$bswapBig") && w == 64.0) => call("$writeAt", vec![b, o, glob(&t), a[0].clone(), E::Bool(true)]), _ => call("$writeAt", vec![b, o, glob(&t), x]) })
            }
            // a number read from an array's bytes: one read of those bytes, without copying them
            (E::Glob(g), [E::Call(h, a), t]) if g == "$readNum" && **h == glob("$arr") && matches!(&a[0], E::Call(p, q) if **p == glob("$ptrArr") && q.len() == 2 && elem_parts(&q[0]).is_some()) => {
                let E::Call(_, q) = &a[0] else { unreachable!() }; let (b, o) = elem_parts(&q[0]).unwrap();
                Some(call("$readAt", vec![b, o, q[1].clone(), t.clone()]))
            }
            // $bits and $readNum copy what they read, so the array need not be copied first
            (E::Glob(g), [E::Call(h, a), t]) if (g == "$bits" || g == "$readNum") && a.is_empty() && matches!(&**h, E::Mem(_, m) if m == "slice") => { let E::Mem(x, _) = &**h else { unreachable!() }; Some(call(g, vec![(**x).clone(), t.clone()])) }
            // from_be_bytes: a byte-swapped read is a big-endian read
            (E::Glob(g), [E::Call(h, a), E::Num(w)]) if (g == "$bswapBig" && *w == 64.0 || g == "$bswap" && (*w == 32.0 || *w == 16.0)) && **h == glob("$readAt") && a.len() == 4 => { let mut a = a.clone(); a.push(E::Bool(true)); Some(call("$readAt", a)) }
            (E::Glob(g), [E::Call(h, a)]) if g == "Number" && matches!(&**h, E::Glob(h) if h == "BigInt") => Some(a[0].clone()),
            // `BigInt.asUintN(64, literal)`: the literal wrapped
            (E::Glob(g), [E::Num(n), E::Big(k)]) if (g == "BigInt.asUintN" || g == "BigInt.asIntN") && (*n == 64.0 || *n == 32.0) => k.parse::<i128>().ok().map(|k| {
                let bits = *n as u32;
                let m = (k as u128) & ((1u128 << bits) - 1);
                E::Big(if g == "BigInt.asIntN" && m >> (bits - 1) == 1 { (m as i128 - (1i128 << bits)).to_string() } else { m.to_string() })
            }),
            (E::Glob(g), [E::Num(n), E::Call(h, a)]) if g == "BigInt.asUintN" && *n >= 32.0 && matches!(&**h, E::Glob(h) if h == "BigInt") && is_u32(&a[0]) => Some(E::Call(h.clone(), a.clone())),
            (E::Glob(g), [E::Num(n)]) if g == "BigInt" && n.fract() == 0.0 => Some(E::Big(format!("{}", *n as i64))),
            (E::Glob(g), [p, E::Num(n), ..]) if g == "$padd" && *n == 0.0 => Some(p.clone()),
            // two steps of the same element size are one
            (E::Glob(g), [E::Call(h, a), y, rest @ ..]) if g == "$padd" && **h == glob("$padd") && a.len() >= 2 && a[2..] == *rest && fx(y).pure() => { let mut s = bin("|", bin("+", a[1].clone(), y.clone()), num(0)); simp(&mut s); let mut v = vec![a[0].clone(), s]; v.extend(rest.iter().cloned()); Some(call("$padd", v)) }
            (E::Glob(g), [E::Ref(p), n, ..]) if g == "$padd" => match &**p { E::Idx(o, i) => { let mut s = bin("+", (**i).clone(), n.clone()); simp(&mut s); Some(E::Ref(b(idx((**o).clone(), s)))) } _ => None },
            (E::Glob(g), [E::Ref(p), n]) if g == "$slice" => match &**p { E::Idx(o, i) => Some(E::New("Slice".into(), vec![(**o).clone(), (**i).clone(), n.clone()])), _ => None },
            (E::Glob(g), [E::Ref(p), ..]) if g == "$vecFrom" => match &**p { E::Idx(o, i) if **i == E::Num(0.0) => Some(E::New("Vec".into(), vec![(**o).clone(), E::Num(0.0)])), _ => None },
            // `$tidEq` only reads the two TypeIds: a copy made to pass one by value (`ty.slice()`) is not needed
            (E::Glob(g), [x, y]) if g == "$tidEq" && (is_copy_call(x) || is_copy_call(y)) => Some(call(g, vec![uncopied(x), uncopied(y)])),
            // formatting that cannot fail needs no try (numbers and text); nor does format! or panic!, which panic
            // as an uncaught failure does (`$fmtFailed`)
            (E::Glob(g), [x]) if g == "$fmtTry" && !may_fail_fmt(x) => Some(x.clone()),
            (E::Glob(g), [E::Call(h, k), rest @ ..]) if (g == "$string" || g == "$panic") && **h == glob("$fmtTry") && k.len() == 1 => {
                let mut a = vec![k[0].clone()]; a.extend(rest.iter().cloned()); Some(call(g, a))
            }
            // print!("..\n") that may fail: println, the try kept (print! panics with its own message)
            (E::Glob(g), [E::Call(h, k)]) if g == "$print" && **h == glob("$fmtTry") && matches!(k.as_slice(), [E::Tmpl(ps)] if matches!(ps.last(), Some(Part::Lit(l)) if l.ends_with('\n'))) => {
                let [E::Tmpl(ps)] = k.as_slice() else { unreachable!() };
                let mut ps = ps.clone(); let Some(Part::Lit(l)) = ps.pop() else { unreachable!() }; let n = l[..l.len() - 1].to_string(); if !n.is_empty() || ps.is_empty() { ps.push(Part::Lit(n)) }
                Some(call("$println", vec![call("$fmtTry", vec![E::Tmpl(ps)])]))
            }
            (E::Glob(g), [E::Tmpl(ps)]) if g == "$print" => match ps.last() { Some(Part::Lit(l)) if l.ends_with('\n') => {
                let mut ps = ps.clone(); let n = l[..l.len() - 1].to_string(); ps.pop(); if !n.is_empty() || ps.is_empty() { ps.push(Part::Lit(n)) }
                Some(call("$println", vec![E::Tmpl(ps)])) } _ => None },
            // a literal printed as it is need not be a Text
            (E::Glob(g), [E::Call(h, a)]) if (g == "$print" || g == "$println" || g == "$eprint") && **h == glob("$s") && a.len() == 1 && matches!(a[0], E::Str(_)) => Some(call(g, a.clone())),
            (E::Glob(g), [E::Str(l)]) if g == "$print" && l.ends_with('\n') => Some(call("$println", vec![E::Str(l[..l.len() - 1].to_string())])),
            (E::Glob(g), [E::Call(h, l)]) if g == "$owned" && **h == glob("$s") => Some(call("$string", vec![l[0].clone()])),
            _ => None,
        },
        E::Mem(n, f) if f == "b" || f == "o" || f == "len" => None.or_else(|| match (&**n, f.as_str()) { (E::New(c, a), "b") if c == "Vec" => if fx(&a[1]).writes { None } else { Some(a[0].clone()) }, (E::New(c, a), _) if c == "Slice" && a.len() == 3 => { let i = match f.as_str() { "b" => 0, "o" => 1, _ => 2 }; if a.iter().enumerate().all(|(j, x)| j == i || !fx(x).writes) { Some(a[i].clone()) } else { None } } _ => None }),
        // [x; 4] read as a u32
        E::Idx(a, z) if **z == E::Num(0.0) => match &**a {
            E::Call(g, k) if **g == glob("$bits") && k.len() == 2 && k[1] == glob("Uint32Array") && fill4(&k[0]).is_some() => fill4(&k[0]).map(|x| match x { E::Num(n) if n >= 0.0 && n < 256.0 => E::Num(n * 16843009.0), x => bin(">>>", call("Math.imul", vec![x, num(16843009)]), num(0)) }),
            _ => None,
        },
        E::Fmt(ps, args) => match &**args {
            E::Arr(items) if ps.iter().all(|p| match p { Piece::Arg { index, .. } => matches!(items[*index], E::FmtArg(..)), _ => true }) => {
                let mut parts = vec![];
                for p in ps.iter() { match p {
                    Piece::Lit(l) => parts.push(Part::Lit(l.clone())),
                    Piece::Arg { index, spec } => { let E::FmtArg(now, v, f) = &items[*index] else { unreachable!() };
                        parts.push(Part::Ex(match (now, spec) {
                            (Some(k), None) => E::FmtNow(*k, v.clone()),
                            (Some(FmtKind::F64), Some(s)) if s.ends_with(|c: char| c.is_ascii_digit()) && fixed(s).is_some() => call("$fixed", vec![(**v).clone(), num(fixed(s).unwrap())]),
                            (_, None) => call("$show", vec![(**v).clone(), (**f).clone()]),
                            (_, Some(s)) => { let mut a = vec![(**v).clone(), (**f).clone()]; a.extend(s.split(", ").map(|x| match x.strip_prefix('@') { Some(k) => items[k.parse::<usize>().unwrap()].clone(), None => E::Num(x.parse().unwrap()) })); call("$show", a) }
                        })) }
                } }
                // flatten text that is already known
                let mut flat: Vec<Part> = vec![];
                for p in parts { let p = match p { Part::Ex(E::FmtNow(FmtKind::Str, x)) => match *x { E::Call(h, a) if *h == glob("$s") && matches!(a[0], E::Str(_)) => { let E::Str(t) = &a[0] else { unreachable!() }; Part::Lit(t.clone()) } x => Part::Ex(E::FmtNow(FmtKind::Str, b(x))) },
                        Part::Ex(E::FmtNow(FmtKind::Plain, x)) if matches!(*x, E::Num(n) if n.fract() == 0.0) => { let E::Num(n) = *x else { unreachable!() }; Part::Lit(format!("{}", n as i64)) }
                        p => p };
                    if let (Some(Part::Lit(a)), Part::Lit(c)) = (flat.last_mut(), &p) { a.push_str(c); continue }
                    flat.push(p) }
                Some(E::Tmpl(flat))
            }
            _ => None,
        },
        E::Tmpl(ps) if ps.iter().any(|p| matches!(p, Part::Ex(E::Str(_)))) => { let mut out: Vec<Part> = vec![]; for p in ps.iter() { let p = match p { Part::Ex(E::Str(s)) => Part::Lit(s.clone()), p => p.clone() }; if let (Some(Part::Lit(a)), Part::Lit(c)) = (out.last_mut(), &p) { a.push_str(c) } else { out.push(p) } } Some(E::Tmpl(out)) }
        E::Tmpl(ps) if ps.iter().all(|p| matches!(p, Part::Lit(_))) => Some(E::Str(ps.iter().map(|p| if let Part::Lit(l) = p { l.as_str() } else { "" }).collect())),
        _ => None,
    };
    if let Some(n) = new { *e = n; simp(e); }
}
/// `x.slice()`: a copy of an array value
fn is_copy_call(e: &E) -> bool { matches!(e, E::Call(m, a) if a.is_empty() && matches!(&**m, E::Mem(_, f) if f == "slice")) }
/// `x` for `x.slice()`
fn uncopied(e: &E) -> E { match e { E::Call(m, a) if a.is_empty() => match &**m { E::Mem(x, f) if f == "slice" => (**x).clone(), _ => e.clone() }, _ => e.clone() } }
/// Whether formatting `e` may run a formatting impl that returns Err (`$show`, `$args`), or anything else unknown
fn may_fail_fmt(e: &E) -> bool {
    let mut y = false;
    e.walk(&mut |x| match x { E::Fmt(..) | E::FmtArg(..) | E::Inline(_) | E::Arrow(..) => y = true, E::Call(g, _) if !pure_fn(g) => y = true, _ => {} });
    y
}
/// `{:.N}` with no other options: N
fn fixed(s: &str) -> Option<u32> { if s.contains('@') { return None } let v: Vec<u32> = s.split(", ").map(|x| x.parse().unwrap_or(0)).collect(); if v.len() == 3 && v[1] == 0 && v[0] == 0x7000_0020 { Some(v[2]) } else { None } }
pub fn is_bool(e: &E) -> bool {
    match e {
        E::Bool(_) | E::Un("!", _) | E::Bin("===" | "!==" | "<" | ">" | "<=" | ">=" | "<f" | ">f" | "<=f" | ">=f" | "instanceof", ..) => true,
        E::Bin("&&" | "||", x, y) => is_bool(x) && is_bool(y),
        E::Call(f, _) => matches!(&**f, E::Glob(g) if g == "$peq" || g == "Number.isNaN" || g == "$streq" || g == "$isErr" || g == "$isDyn" || g == "$tidEq"),
        _ => false,
    }
}
pub fn is_u32(e: &E) -> bool {
    match e {
        E::Num(n) => *n >= 0.0 && n.fract() == 0.0 && *n <= 4294967295.0,
        E::Bin(">>>", ..) => true,
        E::Bin("&", x, y) => matches!((&**x, &**y), (E::Num(n), _) | (_, E::Num(n)) if *n >= 0.0 && n.fract() == 0.0 && *n <= 2147483647.0),
        E::Mem(_, f) => f == "len",
        _ => false,
    }
}
pub fn is_i32(e: &E) -> bool {
    match e {
        E::Num(n) => n.fract() == 0.0 && n.abs() <= 2147483647.0,
        E::Bin("|" | "&" | "^" | "<<" | ">>", ..) => true,
        E::Call(f, _) => matches!(&**f, E::Glob(g) if g == "Math.imul" || g == "Math.clz32"),
        _ => false,
    }
}
pub fn is_int(e: &E) -> bool { is_u32(e) || is_i32(e) || matches!(e, E::Var(_) | E::Mem(..) | E::Idx(..) | E::Call(..)) && !matches!(e, E::Call(..)) }
pub fn simp_all(e: &mut E) { e.walk_mut(&mut simp) }
/// `e === k`, for `e` a tree of conditionals whose tests only read: in terms of the tests (`c ? 1 : d ? 2 : 0` is 2
/// when `!c && d`, and `c ? x : 2` is 2 when `!c || x === 2`)
fn cond_is(e: &E, k: &E) -> Option<E> {
    match e {
        E::Cond(c, x, y) => {
            if !is_bool(c) || fx(c).writes { return None }
            let (x, y) = (cond_is(x, k)?, cond_is(y, k)?);
            let c = (**c).clone();
            let mut r = match (&x, &y) {
                (E::Bool(true), E::Bool(false)) => c,
                (E::Bool(false), E::Bool(true)) => not(c),
                (E::Bool(p), E::Bool(q)) if p == q => x.clone(),
                (E::Bool(true), _) => bin("||", c, y),
                (E::Bool(false), _) => bin("&&", not(c), y),
                (_, E::Bool(true)) => bin("||", not(c), x),
                (_, E::Bool(false)) => bin("&&", c, x),
                // (no shorter than the comparison)
                _ => return None,
            };
            simp(&mut r);
            Some(r)
        }
        e if e.is_lit() => Some(E::Bool(lit_eq(e, k))),
        e if !fx(e).writes => { let mut r = bin("===", e.clone(), k.clone()); simp(&mut r); Some(r) }
        _ => None,
    }
}
/// Does `r` being true make `l` true? For the tests of an enum's variants (rep.rs EnumAny): `typeof x === "number"`
/// means `x !== null` and `typeof x !== "bigint"`, `$isDyn(x)` means `x !== null`.
fn implies(r: &E, l: &E) -> bool {
    let typeof_is = |e: &E| match e { E::Bin("===", t, s) => match (&**t, &**s) { (E::Un("typeof", x), E::Str(s)) => Some(((**x).clone(), s.clone())), _ => None }, _ => None };
    let what = match r {
        E::Call(g, a) if **g == glob("$isDyn") && a.len() == 1 => Some((a[0].clone(), None)),
        _ => typeof_is(r).map(|(x, s)| (x, Some(s))),
    };
    let Some((x, s)) = what else { return false };
    match l {
        E::Bin("!==", y, n) if **n == E::Null && **y == x => s.as_deref() != Some("object"),
        E::Bin("!==", t, k) => match (&**t, &**k) {
            (E::Un("typeof", y), E::Str(k)) if **y == x => match &s { Some(s) => s != k, None => k != "object" && k != "function" },
            _ => false,
        },
        _ => false,
    }
}
/// The target of an assignment: its parts are values, but the target itself must stay a place.
pub fn simp_lhs(l: &mut E) {
    for k in l.kids_mut() { simp_all(k) }
    if let E::Mem(p, f) = l { if f == "$v" { if let E::Ref(x) = &**p { *l = (**x).clone(); simp_lhs(l) } } }
}
/// Rewrites every expression of a statement, then simplifies.
fn rewrite(s: &mut S, f: &mut dyn FnMut(&mut E)) {
    match &mut *s {
        S::Assign(E::Var(_), e) => { e.walk_mut(f); simp_all(e) }
        S::Assign(l, e) => { l.walk_mut(f); simp_lhs(l); e.walk_mut(f); simp_all(e) }
        s2 => for e in sexprs_mut(s2) { e.walk_mut(f); simp_all(e) },
    }
    // a store through a pointer made for it: `$padd(p, n, s).$v = x`  ->  `$setAt(p, n, s, x)`
    if let S::Assign(E::Mem(p, m), e) = &*s {
        if m == "$v" { if let E::Call(g, a) = &**p { if **g == glob("$padd") && (a.len() == 2 || a.len() == 3) {
            let mut a = a.clone(); if a.len() == 2 { a.push(num(1)) } a.push(e.clone());
            *s = S::Expr(call("$setAt", a));
        } } }
    }
}

// ---------------------------------------------------------------- optimizer on the control-flow graph

struct Counts { uses: Vec<usize>, defs: Vec<usize> }
fn counts(f: &Func) -> Counts {
    let mut c = Counts { uses: vec![0; f.vars.len()], defs: vec![0; f.vars.len()] };
    for p in &f.params { c.defs[*p] += 1 }
    for bl in &f.blocks {
        for s in &bl.s {
            match s { S::Assign(E::Var(v), e) => { c.defs[*v] += 1; e.walk(&mut |x| if let E::Var(v) = x { c.uses[*v] += 1 }) }
                _ => for e in sexprs(s) { e.walk(&mut |x| if let E::Var(v) = x { c.uses[*v] += 1 }) } }
        }
        if let Some(e) = bl.t.expr() { e.walk(&mut |x| if let E::Var(v) = x { c.uses[*v] += 1 }) }
    }
    c
}

pub fn preds(f: &Func) -> Vec<Vec<usize>> {
    let mut p = vec![vec![]; f.blocks.len()];
    let mut seen = vec![false; f.blocks.len()];
    let mut st = vec![0];
    while let Some(x) = st.pop() {
        if std::mem::replace(&mut seen[x], true) { continue }
        for s in f.blocks[x].t.succ() { p[s].push(x); st.push(s) }
    }
    p
}

fn diverges(bl: &Blk) -> bool { matches!(bl.t, T::Unreachable) && matches!(bl.s.as_slice(), [S::Expr(E::Call(..))]) }
fn cleanup(f: &mut Func) -> bool {
    let mut changed = false;
    // simplify terminators
    for i in 0..f.blocks.len() {
        if let Some(e) = f.blocks[i].t.expr_mut() { simp_all(e) }
        let new = match &f.blocks[i].t {
            T::If(E::Bool(v), x, y) => Some(T::Goto(if *v { *x } else { *y })),
            T::If(c, x, y) if x == y => { if fx(c).pure() || !fx(c).writes { Some(T::Goto(*x)) } else { None } }
            T::If(E::Un("!", c), x, y) => Some(T::If((**c).clone(), *y, *x)),
            T::Switch(E::Cond(c, p, q), cs, d) if p.is_lit() && q.is_lit() => {
                let find = |k: &E| cs.iter().find(|x| lit_eq(&x.0, k)).map(|x| x.1).or(*d);
                match (find(p), find(q)) { (Some(x), Some(y)) => Some(T::If((**c).clone(), x, y)), _ => None }
            }
            // a chain of tests (an enum's discriminant, rep.rs EnumAny): the first test, then a switch on the rest
            T::Switch(E::Cond(c, p, q), cs, d) if p.is_lit() && matches!(**q, E::Cond(..)) && !fx(c).writes && cs.iter().find(|x| lit_eq(&x.0, p)).map(|x| x.1).or(*d).is_some() => {
                let x = cs.iter().find(|x| lit_eq(&x.0, p)).map(|x| x.1).or(*d).unwrap();
                let (c, rest) = ((**c).clone(), Blk { s: vec![], t: T::Switch((**q).clone(), cs.clone(), *d) });
                f.blocks.push(rest);
                Some(T::If(c, x, f.blocks.len() - 1))
            }
            T::Switch(e, cs, d) if e.is_lit() => cs.iter().find(|x| lit_eq(&x.0, e)).map(|x| x.1).or(*d).map(T::Goto),
            T::Switch(e, cs, d) => {
                let dead = |x: usize| f.blocks[x].s.is_empty() && matches!(f.blocks[x].t, T::Unreachable);
                let mut cs2: Vec<_> = cs.iter().filter(|x| !dead(x.1)).cloned().collect();
                let mut d2 = d.filter(|x| !dead(*x));
                if d2.is_none() && !cs2.is_empty() { d2 = Some(cs2.pop().unwrap().1) }
                if let Some(dd) = d2 { cs2.retain(|x| x.1 != dd) }
                match (cs2.len(), d2) {
                    (0, Some(x)) => Some(T::Goto(x)),
                    (1, Some(y)) => Some(T::If(bin("===", e.clone(), cs2[0].0.clone()), cs2[0].1, y)),
                    (0, None) => Some(T::Unreachable),
                    _ => if cs2.len() != cs.len() || d2 != *d { Some(T::Switch(e.clone(), cs2, d2)) } else { None },
                }
            }
            T::If(c, x, y) if x != y && (diverges(&f.blocks[*x]) || diverges(&f.blocks[*y])) && !fx(c).writes => {
                let (c, x, y) = (c.clone(), *x, *y);
                let (c, x, y) = if diverges(&f.blocks[x]) { (c, x, y) } else { (not(c), y, x) };
                let S::Expr(m) = f.blocks[x].s[0].clone() else { unreachable!() };
                f.blocks[i].s.push(S::Check(c, m));
                Some(T::Goto(y))
            }
            T::If(c, x, y) => {
                let dead = |x: usize| f.blocks[x].s.is_empty() && matches!(f.blocks[x].t, T::Unreachable);
                if dead(*x) && !fx(c).writes { Some(T::Goto(*y)) } else if dead(*y) && !fx(c).writes { Some(T::Goto(*x)) } else { None }
            }
            _ => None,
        };
        if let Some(t) = new { f.blocks[i].t = t; changed = true }
    }
    // thread empty blocks, duplicate small returns
    for i in 0..f.blocks.len() {
        let mut t = f.blocks[i].t.clone();
        let mut ch = false;
        t.map_succ(&mut |mut s| {
            for _ in 0..8 { match &f.blocks[s] { Blk { s: ss, t: T::Goto(n) } if ss.is_empty() && *n != s => { s = *n; ch = true } _ => break } }
            s
        });
        if let T::Goto(s) = t {
            if f.blocks[s].s.is_empty() && s != i {
                if let T::Return(r) = &f.blocks[s].t { t = T::Return(r.clone()); ch = true }
                else if let T::Unreachable = &f.blocks[s].t { t = T::Unreachable; ch = true }
            }
        }
        if ch { f.blocks[i].t = t; changed = true }
    }
    // merge straight lines
    let p = preds(f);
    for i in 0..f.blocks.len() {
        let mut last = i;
        loop {
            let T::Goto(s) = f.blocks[i].t else { break };
            if s == i || s == 0 || p[s].len() != 1 || p[s][0] != last { break }
            last = s;
            // `i` must be the only predecessor; p may be stale only in the direction of extra entries
            let bl = std::mem::replace(&mut f.blocks[s], Blk { s: vec![], t: T::Unreachable });
            f.blocks[i].s.extend(bl.s);
            f.blocks[i].t = bl.t;
            changed = true;
            if changed && f.blocks[i].t.succ().contains(&i) { break }
        }
    }
    changed
}

/// Turns `if (c) x = p; else x = q;` into `x = c ? p : q`.
fn diamonds(f: &mut Func) -> bool {
    let mut changed = false;
    let p = preds(f);
    for i in 0..f.blocks.len() {
        let T::If(c, x, y) = f.blocks[i].t.clone() else { continue };
        if x == y || p[x].len() != 1 || p[y].len() != 1 { continue }
        let one = |k: usize| -> Option<(V, E, T)> {
            match f.blocks[k].s.as_slice() { [S::Assign(E::Var(v), e)] if size(e) <= 14 => Some((*v, e.clone(), f.blocks[k].t.clone())), _ => None }
        };
        let (Some((v1, e1, t1)), Some((v2, e2, t2))) = (one(x), one(y)) else { continue };
        if v1 != v2 { continue }
        let (T::Goto(j1), T::Goto(j2)) = (&t1, &t2) else { continue };
        if j1 != j2 { continue }
        let mut e = E::Cond(b(c), b(e1), b(e2));
        simp_all(&mut e);
        f.blocks[i].s.push(S::Assign(E::Var(v1), e));
        f.blocks[i].t = T::Goto(*j1);
        f.blocks[x] = Blk { s: vec![], t: T::Unreachable };
        f.blocks[y] = Blk { s: vec![], t: T::Unreachable };
        changed = true;
    }
    changed
}
/// `JS_LABELS=1`: leave out the passes that rebuild `&&`/`||` and sink shared statements (shortcircuit, sink), and
/// tree.rs's `else` for a break out of a block: the output of before, with more labelled blocks
pub fn labels() -> bool { static N: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *N.get_or_init(|| std::env::var_os("JS_LABELS").is_some()) }
/// A test whose block does nothing else, reached only from another test, joins it: `if (a) { if (b) X else C } else C`
/// is `if (a && b) X else C`. `b` is still only evaluated when `a` holds. Without this, the structure needs a labelled
/// block and a break for the shared `C`.
fn shortcircuit(f: &mut Func) -> bool {
    let p = preds(f);
    let mut ch = false;
    // a test alone in its block, with one way in (counts only fall as blocks join, so `p` stays safe to use)
    let alone = |f: &Func, k: usize, a: usize| -> Option<(E, usize, usize)> {
        if k == 0 || k == a || p[k].len() != 1 || !f.blocks[k].s.is_empty() { return None }
        match &f.blocks[k].t { T::If(c, x, y) if x != y && *x != k && *y != k => Some((c.clone(), *x, *y)), _ => None }
    };
    for a in 0..f.blocks.len() {
        if a != 0 && p[a].is_empty() { continue }
        loop {
            let T::If(c, t, e) = &f.blocks[a].t else { break };
            let (c, t, e) = (c.clone(), *t, *e);
            if t == e { break }
            let (new, gone) = if let Some((d, x, y)) = alone(f, t, a).filter(|(_, x, y)| *x == e || *y == e) {
                (if y == e { T::If(bin("&&", c, d), x, e) } else { T::If(bin("&&", c, not(d)), y, e) }, t)
            } else if let Some((d, x, y)) = alone(f, e, a).filter(|(_, x, y)| *x == t || *y == t) {
                (if x == t { T::If(bin("||", c, d), t, y) } else { T::If(bin("||", c, not(d)), t, x) }, e)
            } else { break };
            f.blocks[a].t = new;
            if let Some(x) = f.blocks[a].t.expr_mut() { simp_all(x) }
            f.blocks[gone] = Blk { s: vec![], t: T::Unreachable };
            ch = true;
        }
    }
    ch
}
/// Statements that every way into a block ends with move into the block: `if (c) { a; x = y } else { x = y }` is
/// `if (c) { a } x = y`, and the empty branch it leaves needs no label to skip what the other one does.
fn sink(f: &mut Func) -> bool {
    let p = preds(f);
    let mut ch = false;
    for m in 1..f.blocks.len() {
        let ps = &p[m];
        if ps.len() < 2 || !ps.iter().all(|&q| q != m && matches!(f.blocks[q].t, T::Goto(g) if g == m)) { continue }
        loop {
            let Some(last) = f.blocks[ps[0]].s.last().cloned() else { break };
            if matches!(last, S::Let(..)) || matches!(&last, S::Expr(e) if is_marker_e(e)) { break }
            if !ps.iter().all(|&q| f.blocks[q].s.last() == Some(&last)) { break }
            for &q in ps { f.blocks[q].s.pop(); }
            f.blocks[m].s.insert(0, last);
            ch = true;
        }
    }
    ch
}
/// Immediate dominators (Cooper, Harvey and Kennedy), given the reverse postorder, each block's place in it, and the
/// predecessors; usize::MAX for a block that cannot be reached.
pub fn idoms(order: &[usize], num: &[usize], p: &[Vec<usize>]) -> Vec<usize> {
    let mut idom = vec![usize::MAX; num.len()];
    idom[0] = 0;
    loop {
        let mut ch = false;
        for &x in order.iter().skip(1) {
            let mut d = usize::MAX;
            for &q in &p[x] {
                if idom[q] == usize::MAX { continue }
                d = if d == usize::MAX { q } else { let (mut a, mut c) = (q, d); while a != c { while num[a] > num[c] { a = idom[a] } while num[c] > num[a] { c = idom[c] } } a };
            }
            if idom[x] != d { idom[x] = d; ch = true }
        }
        if !ch { return idom }
    }
}
/// `if (a) { s; if (b) { x = v; break L } } x = null`: a constant that a variable gets on the way out of tests at
/// different depths, where every other way sets it before reading it, is given where the tests start
/// (`x = null; if (a) { s; if (b) x = v }`), and nothing is left to skip.
fn hoist_default(f: &mut Func) -> bool {
    let p = preds(f);
    let order = rpo(f);
    let mut num = vec![usize::MAX; f.blocks.len()];
    for (i, x) in order.iter().enumerate() { num[*x] = i }
    let idom = idoms(&order, &num, &p);
    let live = liveness(f);
    let mut done: Vec<V> = vec![];
    let mut ch = false;
    for &d in &order {
        if d == 0 || p[d].len() < 2 || !matches!(f.blocks[d].t, T::Goto(_)) { continue }
        let (x, e) = match f.blocks[d].s.as_slice() { [S::Assign(E::Var(x), e)] if e.is_lit() || matches!(e, E::Arr(a) if a.is_empty()) => (*x, e.clone()), _ => continue };
        let a = idom[d];
        if f.vars[x].cell || done.contains(&x) || a == d || !p[d].iter().any(|&q| q != a && matches!(f.blocks[q].t, T::If(..) | T::Switch(..))) { continue }
        // dead where `a` ends (its test does not read it)
        if f.blocks[a].t.expr().is_some_and(|c| c.count(x) > 0) || f.blocks[a].t.succ().iter().any(|&s| live.has(s, x)) { continue }
        // nothing on the way from `a` to `d` sets it
        let (mut seen, mut st, mut ok) = (vec![a, d], p[d].clone(), true);
        while let Some(b) = st.pop() {
            if seen.contains(&b) { continue }
            seen.push(b);
            if seen.len() > 64 || f.blocks[b].s.iter().any(|s| matches!(s, S::Assign(E::Var(y), _) if *y == x)) { ok = false; break }
            st.extend(p[b].iter().copied());
        }
        // nor a closure
        if !ok || f.blocks.iter().any(|bl| bl.s.iter().any(|s| sexprs(s).iter().any(|e| e.has_arrow() && e.count(x) > 0))) { continue }
        f.blocks[d].s.clear();
        f.blocks[a].s.push(S::Assign(E::Var(x), e));
        done.push(x);
        ch = true;
    }
    ch
}
pub fn size(e: &E) -> usize { 1 + e.kids().iter().map(|k| size(k)).sum::<usize>() }

/// Live-in variables per block, as bitsets (64 variables a word).
pub struct Live { words: usize, bits: Vec<u64> }
impl Live {
    pub fn has(&self, b: usize, v: V) -> bool { self.bits[b * self.words + v / 64] >> (v % 64) & 1 == 1 }
    /// variables live at the end of block `b`: the union over its successors
    pub fn out(&self, f: &Func, b: usize) -> Vec<u64> {
        let mut o = vec![0u64; self.words];
        for s in f.blocks[b].t.succ() { for (w, x) in o.iter_mut().zip(&self.bits[s * self.words..(s + 1) * self.words]) { *w |= *x } }
        o
    }
}
pub fn bit(set: &[u64], v: V) -> bool { set[v / 64] >> (v % 64) & 1 == 1 }

/// Backward liveness with a worklist: a block is looked at again only when a successor's live-in set grew.
pub fn liveness(f: &Func) -> Live {
    let (n, nb) = (f.vars.len(), f.blocks.len()); let w = n.div_ceil(64).max(1);
    let mut gen_ = vec![0u64; nb * w];
    let mut kill = vec![0u64; nb * w];
    for (i, bl) in f.blocks.iter().enumerate() {
        let (g, k) = (&mut gen_[i * w..(i + 1) * w], &mut kill[i * w..(i + 1) * w]);
        let mut usee = |e: &E, k: &[u64], g: &mut [u64]| e.walk(&mut |x| if let E::Var(v) = x { if !bit(k, *v) { g[*v / 64] |= 1 << (*v % 64) } });
        for s in &bl.s {
            match s {
                S::Assign(E::Var(v), e) => { usee(e, k, g); k[*v / 64] |= 1 << (*v % 64) }
                _ => for e in sexprs(s) { usee(e, k, g) }
            }
        }
        if let Some(e) = bl.t.expr() { usee(e, k, g) }
    }
    let mut preds: Vec<Vec<usize>> = vec![vec![]; nb];
    for (i, bl) in f.blocks.iter().enumerate() { for s in bl.t.succ() { preds[s].push(i) } }
    let mut bits = vec![0u64; nb * w];
    let mut queued = vec![true; nb];
    let mut work: Vec<usize> = (0..nb).collect(); // popped from the end: last blocks first, as liveness flows backwards
    let mut out = vec![0u64; w];
    while let Some(i) = work.pop() {
        queued[i] = false;
        out.iter_mut().for_each(|x| *x = 0);
        for s in f.blocks[i].t.succ() { for (o, x) in out.iter_mut().zip(&bits[s * w..(s + 1) * w]) { *o |= *x } }
        let mut grew = false;
        for j in 0..w {
            let l = gen_[i * w + j] | (out[j] & !kill[i * w + j]);
            if l & !bits[i * w + j] != 0 { bits[i * w + j] |= l; grew = true }
        }
        if grew { for &p in &preds[i] { if !queued[p] { queued[p] = true; work.push(p) } } }
    }
    Live { words: w, bits }
}

/// Can `e`, evaluated earlier, be moved past `s` without changing meaning?
fn blocked(e: &E, fe: Fx, s: &S) -> bool {
    if let Some(v) = sdef(s) { if e.count(v) > 0 { return true } }
    let fs = sfx(s);
    if fe.writes && (fs.reads || fs.writes || fs.throws) { return true }
    if fe.throws && (fs.writes || fs.throws) { return true }
    if fe.reads && fs.writes { return true }
    false
}
#[derive(PartialEq)]
enum W { Before, Found, Bad }
/// Walks `e` in evaluation order until the variable, checking what was evaluated before it.
fn order(e: &E, v: V, fe: Fx, st: &mut W) {
    if *st != W::Before { return }
    if *e == E::Var(v) { *st = W::Found; return }
    match e {
        E::Cond(c, x, y) => {
            order(c, v, fe, st);
            if *st == W::Before && (x.count(v) > 0 || y.count(v) > 0) {
                if fe.writes || fe.throws { *st = W::Bad; return }
                order(x, v, fe, st); order(y, v, fe, st);
            }
        }
        E::Bin("&&" | "||", x, y) => {
            order(x, v, fe, st);
            if *st == W::Before && y.count(v) > 0 { if fe.writes || fe.throws { *st = W::Bad; return } order(y, v, fe, st); }
        }
        E::Ref(p) => for k in p.kids() { order(k, v, fe, st) },
        // the body of an arrow runs later, perhaps many times
        E::Arrow(..) => { if e.count(v) > 0 { *st = W::Bad; return } }
        // formatting happens after all arguments are computed, so do not move work into one argument
        E::FmtArg(..) if fe.writes && e.count(v) > 0 => { *st = W::Bad; return }
        _ => for k in e.kids() { order(k, v, fe, st) },
    }
    if *st == W::Before {
        let n = fx_node(e);
        if (fe.writes && (n.reads || n.writes || n.throws)) || (fe.reads && n.writes) { *st = W::Bad }
    }
}
const ALL: Fx = Fx { reads: true, writes: true, throws: true };
pub fn order_ok(e: &E, v: V) -> bool { let mut st = W::Before; order(e, v, ALL, &mut st); st == W::Found }
pub fn stmt_order_ok(s: &S, v: V) -> bool { order_stmt(s, v, ALL) }
fn order_stmt(s: &S, v: V, fe: Fx) -> bool {
    let mut st = W::Before;
    match s {
        S::Assign(E::Var(_), e) => order(e, v, fe, &mut st),
        S::Assign(l, e) => { for k in l.kids() { order(k, v, fe, &mut st) } order(e, v, fe, &mut st) }
        S::Expr(e) => order(e, v, fe, &mut st),
        S::Check(c, m) => { order(c, v, fe, &mut st); if st == W::Before && (fe.writes || fe.throws) && m.count(v) > 0 { st = W::Bad } else if st == W::Before { order(m, v, fe, &mut st) } }
        _ => return false,
    }
    st == W::Found
}
fn subst(e: &mut E, v: V, by: &E) { e.walk_mut(&mut |x| if *x == E::Var(v) { *x = by.clone() }); simp_all(e) }
fn subst_stmt(s: &mut S, v: V, by: &E) {
    rewrite(s, &mut |x| if *x == E::Var(v) { *x = by.clone() })
}

/// Moves values that are used once into the place that uses them.
fn forward(f: &mut Func) -> bool {
    let live = liveness(f);
    let mut changed = false;
    for bi in 0..f.blocks.len() {
        let out = live.out(f, bi);
        let mut i = 0;
        'next: while i < f.blocks[bi].s.len() {
            let bl = &f.blocks[bi];
            let S::Assign(E::Var(v), e) = &bl.s[i] else { i += 1; continue };
            let (v, e) = (*v, e.clone());
            if f.vars[v].cell || e.count(v) > 0 { i += 1; continue }
            // find the uses of this definition
            let (mut uses, mut at, mut redefined) = (0, None, false);
            for j in i + 1..bl.s.len() {
                let n = suses(&bl.s[j], v);
                if n > 0 { uses += n; if at.is_none() { at = Some(j) } }
                if sdef(&bl.s[j]) == Some(v) { redefined = true; break }
            }
            let mut in_term = 0;
            if !redefined { if let Some(t) = bl.t.expr() { in_term = t.count(v); uses += in_term } }
            let dead_after = redefined || !bit(&out, v);
            if uses == 0 && dead_after {
                let x = fx(&e);
                if !x.writes && !x.throws { f.blocks[bi].s.remove(i); changed = true; continue }
                if f.vars[v].name.is_none() || true { f.blocks[bi].s[i] = S::Expr(e); changed = true; }
                i += 1; continue;
            }
            if uses != 1 || !dead_after { i += 1; continue }
            let fe = fx(&e);
            let end = at.unwrap_or(bl.s.len());
            for k in i + 1..end { if blocked(&e, fe, &bl.s[k]) { i += 1; continue 'next } }
            let ok = match at {
                Some(j) => order_stmt(&bl.s[j], v, fe),
                None => { let mut st = W::Before; order(bl.t.expr().unwrap(), v, fe, &mut st); st == W::Found }
            };
            // a big expression with a user-given name reads better as a variable
            let keep = f.vars[v].name.is_some() && !f.vars[v].weak && size(&e) > 3 && !matches!(at.map(|j| &bl.s[j]), Some(S::Assign(E::Var(_), E::Var(_)))) && !(at.is_none() && matches!(bl.t, T::Return(_)));
            if !ok || (keep && in_term == 0 && !fe.pure()) || size(&e) > 120 { i += 1; continue }
            match at {
                Some(j) => {
                    if let S::Assign(E::Var(w), E::Var(u)) = &f.blocks[bi].s[j] { if *u == v && f.vars[*w].name.is_none() && f.vars[v].name.is_some() { let n = f.vars[v].name.clone(); f.vars[*w].name = n } }
                    subst_stmt(&mut f.blocks[bi].s[j], v, &e)
                }
                None => if let Some(t) = f.blocks[bi].t.expr_mut() { subst(t, v, &e) }
            }
            f.blocks[bi].s.remove(i);
            changed = true;
            i = i.saturating_sub(2);
        }
    }
    changed
}

/// Replaces variables that are plain copies, constants, or pointers to stable places.
fn copies(f: &mut Func) -> bool {
    let c = counts(f);
    let single = |v: V| c.defs[v] == 1;
    let mut map: Vec<Option<E>> = vec![None; f.vars.len()];
    let mut rename: Vec<(V, V)> = vec![];
    let vs = f.vars.clone();
    let cell = |v: V| vs[v].cell;
    let sl = |v: V| vs[v].slice && c.defs[v] == 1;
    fn stable(e: &E, single: &dyn Fn(V) -> bool, sl: &dyn Fn(V) -> bool, cell: &dyn Fn(V) -> bool) -> bool {
        match e {
            E::Mem(o, f) if matches!(f.as_str(), "b" | "o" | "len") && matches!(**o, E::Var(v) if sl(v)) => true,
            E::Bin("+", x, y) => stable(x, single, sl, cell) && stable(y, single, sl, cell) && size(e) < 8 && matches!(**x, E::Mem(..)),
            E::Ref(p) => match &**p { E::Idx(o, i) => stable(o, single, sl, cell) && stable(i, single, sl, cell), _ => false },
            E::Var(v) => single(*v) || cell(*v),
            E::Num(_) | E::Tag(..) | E::Str(_) | E::Bool(_) | E::Null | E::Undef | E::Glob(_) => true,
            E::Big(_) => true,
            _ => false,
        }
    }
    for bl in &f.blocks {
        for s in &bl.s {
            let S::Assign(E::Var(v), e) = s else { continue };
            if !single(*v) || f.vars[*v].cell || c.uses[*v] == 0 { continue }
            if stable(e, &single, &sl, &cell) {
                if let E::Var(u) = e {
                    if *u == *v { continue }
                    if !f.vars[*u].cell && (f.vars[*u].name.is_none() || f.vars[*u].weak) && f.vars[*v].name.is_some() { rename.push((*u, *v)) }
                }
                map[*v] = Some(e.clone());
            } else if matches!(e, E::Call(g, a) if **g == glob("$padd") && (a.len() == 2 || a.len() == 3) && a.iter().all(|x| stable(x, &single, &sl, &cell))) {
                // a pointer made by $padd and used only to read or write through it
                let mut good = true;
                let mut check = |x: &E| {
                    let mut n = 0; let mut d = 0;
                    x.walk(&mut |y| { if *y == E::Var(*v) { n += 1 } if let E::Mem(q, g) = y { if g == "$v" && **q == E::Var(*v) { d += 1 } } });
                    if n != d { good = false }
                };
                for bl in &f.blocks { for s in &bl.s { match s { S::Assign(E::Var(_), e) => check(e), _ => for e in sexprs(s) { check(e) } } } if let Some(e) = bl.t.expr() { check(e) } }
                if good { map[*v] = Some(e.clone()) }
            } else if let E::Ref(p) = e {
                let ok = match &**p { E::Mem(o, _) => stable(o, &single, &sl, &cell), E::Idx(o, i) => stable(o, &single, &sl, &cell) && stable(i, &single, &sl, &cell), _ => false };
                if ok {
                    // only if every use goes through the pointer
                    let mut good = true;
                    let mut check = |x: &E| {
                        let mut n = 0; let mut d = 0;
                        x.walk(&mut |y| { if *y == E::Var(*v) { n += 1 } if let E::Mem(q, g) = y { if g == "$v" && **q == E::Var(*v) { d += 1 } } });
                        if n != d { good = false }
                    };
                    for bl in &f.blocks { for s in &bl.s { match s { S::Assign(E::Var(_), e) => check(e), _ => for e in sexprs(s) { check(e) } } } if let Some(e) = bl.t.expr() { check(e) } }
                    if good { map[*v] = Some(e.clone()) }
                }
            }
        }
    }
    for (u, v) in rename { if f.vars[u].name.is_none() || f.vars[u].weak && !f.params.contains(&u) { f.vars[u].name = f.vars[v].name.clone(); f.vars[u].weak = f.vars[v].weak } }
    if map.iter().all(|m| m.is_none()) { return false }
    // resolve chains, all the way: a variable left in a replacement would name an assignment that is dropped below
    // (0 not yet, 1 in progress, 2 resolved, 3 on a cycle: kept as an assignment)
    fn resolve(v: usize, map: &mut Vec<Option<E>>, st: &mut Vec<u8>) {
        if st[v] != 0 { if st[v] == 1 { st[v] = 3 } return }
        st[v] = 1;
        let Some(mut e) = map[v].take() else { st[v] = 2; return };
        let mut uses = vec![];
        e.walk(&mut |x| if let E::Var(u) = x { uses.push(*u) });
        for u in uses { resolve(u, map, st) }
        if st[v] == 1 {
            e.walk_mut(&mut |x| if let E::Var(u) = x { if let Some(n) = &map[*u] { *x = n.clone() } });
            map[v] = Some(e);
        }
        st[v] = 2;
    }
    let mut st = vec![0u8; map.len()];
    for v in 0..map.len() { resolve(v, &mut map, &mut st) }
    let mut rep = |x: &mut E| if let E::Var(v) = x { if let Some(n) = &map[*v] { *x = n.clone() } };
    for bl in f.blocks.iter_mut() {
        bl.s.retain(|s| !matches!(s, S::Assign(E::Var(v), _) if map[*v].is_some()));
        for s in bl.s.iter_mut() { rewrite(s, &mut rep) }
        if let Some(e) = bl.t.expr_mut() { e.walk_mut(&mut rep); simp_all(e) }
    }
    true
}

/// `x = new T(n); x.$v = y`  ->  `x = y`
fn init_blank(f: &mut Func) -> bool {
    let mut ch = false;
    for bl in f.blocks.iter_mut() {
        let mut i = 0;
        while i < bl.s.len() {
            // (a fresh object, not a pointer whose `$v` is another place's: `new SameAt(p, ..).$v = y` writes to p's)
            let S::Assign(E::Var(x), E::New(c, _)) = &bl.s[i] else { i += 1; continue };
            if matches!(c.as_str(), "Elem" | "FieldRef" | "SubField" | "SameAt" | "Off" | "OffField" | "PunPtr" | "Pun" | "BlkPtr" | "ArrWin" | "Addr" | "ZstAddr") { i += 1; continue }
            let x = *x;
            let Some(j) = (i + 1..bl.s.len()).find(|j| suses(&bl.s[*j], x) > 0 || sdef(&bl.s[*j]) == Some(x)) else { i += 1; continue };
            let y = match &bl.s[j] { S::Expr(E::Call(g, args)) if **g == glob("$setArr") && (args[0] == E::Var(x) || args[0] == call("$arr", vec![E::Var(x)])) => args[1].clone(), S::Assign(E::Mem(o, v), y) if v == "$v" && **o == E::Var(x) => y.clone(), _ => { i += 1; continue } };
            if y.count(x) > 0 { i += 1; continue }
            bl.s[j] = S::Assign(E::Var(x), y);
            bl.s.remove(i);
            ch = true;
        }
    }
    ch
}

/// A boxed local whose box is never passed anywhere does not need the box.
fn uncell(f: &mut Func) -> bool {
    let n = f.vars.len();
    if !f.vars.iter().any(|v| v.cell) { return false }
    let mut bad = vec![false; n];
    fn scan(e: &E, bad: &mut Vec<bool>) {
        match e {
            E::Mem(o, g) if g == "$v" && matches!(**o, E::Var(_)) => {}
            E::Ref(p) if matches!(&**p, E::Mem(o, g) if g == "$v" && matches!(**o, E::Var(_))) => p.walk(&mut |x| if let E::Var(v) = x { bad[*v] = true }),
            E::Arrow(..) => e.walk(&mut |x| if let E::Var(v) = x { bad[*v] = true }),
            E::Call(g, a) if **g == glob("$postinc") => a[0].walk(&mut |x| if let E::Var(v) = x { bad[*v] = true }),
            E::Var(v) => bad[*v] = true,
            _ => for k in e.kids() { scan(k, bad) },
        }
    }
    for bl in &f.blocks { for s in &bl.s { match s { S::Assign(E::Var(v), e) => { bad[*v] = true; scan(e, &mut bad) } s => for e in sexprs(s) { scan(e, &mut bad) } } } if let Some(e) = bl.t.expr() { scan(e, &mut bad) } }
    let ok: Vec<bool> = (0..n).map(|v| f.vars[v].cell && !bad[v]).collect();
    if !ok.iter().any(|x| *x) { return false }
    // outermost last: the value in the box may itself be a pointer
    fn unbox(x: &mut E, ok: &[bool]) { if let E::Mem(o, g) = x { if g == "$v" { if let E::Var(v) = **o { if ok[v] { *x = E::Var(v); return } } } } for k in x.kids_mut() { unbox(k, ok) } }
    for bl in f.blocks.iter_mut() {
        for s in bl.s.iter_mut() { match &mut *s { S::Assign(E::Var(_), e) => unbox(e, &ok), S::Assign(l, e) => { unbox(l, &ok); unbox(e, &ok) } o => for e in sexprs_mut(o) { unbox(e, &ok) } } rewrite(s, &mut |_| {}) }
        if let Some(e) = bl.t.expr_mut() { unbox(e, &ok); simp_all(e) }
    }
    for v in 0..n { if ok[v] { f.vars[v].cell = false } }
    true
}
/// `t = x.slice()` where `t` is only read, element by element, while `x` stays as it is: the copy is not needed, and
/// `t[i]` reads `x[i]`. (Small arrays are copied on every move; in unrolled code such as SHA-512's rounds the copies
/// cost more than the arithmetic.)
fn array_copies(f: &mut Func) -> bool {
    // uses of `t` that only read its elements; None if any other use
    fn reads(e: &E, t: V) -> Option<usize> {
        match e {
            E::Idx(o, k) if **o == E::Var(t) => Some(1 + reads(k, t)?),
            E::Call(m, a) if a.is_empty() && matches!(&**m, E::Mem(o, g) if g == "slice" && **o == E::Var(t)) => Some(1),
            E::Var(v) if *v == t => None,
            E::Ref(p) if matches!(&**p, E::Idx(o, _) if **o == E::Var(t)) => None,
            E::Arrow(..) => if e.count(t) > 0 { None } else { Some(0) },
            e => { let mut n = 0; for k in e.kids() { n += reads(k, t)? } Some(n) }
        }
    }
    // a statement that changes nothing an array local could share: locals, and the scratch buffer
    fn harmless(s: &S, x: V) -> bool {
        let S::Assign(l, e) = s else { return matches!(s, S::Expr(_) | S::Check(..)) && sexprs(s).iter().all(|e| !fx(e).writes && !e.has_arrow()) };
        let lhs_ok = match l { E::Var(v) => *v != x, E::Idx(o, i) => matches!(&**o, E::Glob(g) if g == "$B" || g == "$I" || g == "$S") && !fx(i).writes, _ => false };
        lhs_ok && !fx(e).writes && !e.has_arrow()
    }
    let c = counts(f);
    let mut changed = false;
    for bi in 0..f.blocks.len() {
        let mut i = 0;
        while i < f.blocks[bi].s.len() {
            let ok = (|| {
                let S::Assign(E::Var(t), E::Call(m, a)) = &f.blocks[bi].s[i] else { return None };
                let E::Mem(o, g) = &**m else { return None };
                // a hoisted constant table is never written: its copy can always be dropped when only read
                if let E::Glob(lit) = &**o { if lit.starts_with("LIT") && g == "slice" && a.is_empty() {
                    let t = *t;
                    if c.defs[t] != 1 || f.vars[t].cell || f.params.contains(&t) || c.uses[t] == 0 { return None }
                    let mut n = 0;
                    for bl in &f.blocks { for s in &bl.s { let u = match s { S::Assign(l, e) => { if l.count(t) > 0 { return None } reads(e, t)? } s => sexprs(s).iter().map(|e| reads(e, t)).sum::<Option<usize>>()? }; n += u } if let Some(e) = bl.t.expr() { n += reads(e, t)? } }
                    if n != c.uses[t] { return None }
                    return Some((t, Err((**o).clone()), 0));
                } }
                let E::Var(x) = **o else { return None };
                let t = *t;
                if g != "slice" || !a.is_empty() || t == x || c.defs[t] != 1 || f.vars[t].cell || f.vars[x].cell || f.params.contains(&t) { return None }
                if c.uses[t] == 0 || f.blocks[bi].t.expr().is_some_and(|e| e.count(t) > 0) { return None }
                // every use is in this block, after the copy; x is unchanged up to the last one
                let mut seen = 0; let mut last = i;
                for j in i + 1..f.blocks[bi].s.len() {
                    let s = &f.blocks[bi].s[j];
                    let n = match s { S::Assign(l, e) => { if l.count(t) > 0 { return None } reads(e, t)? } s => sexprs(s).iter().map(|e| reads(e, t)).sum::<Option<usize>>()? };
                    if n > 0 { seen += n; last = j }
                    if seen == c.uses[t] { break }
                }
                if seen != c.uses[t] { return None }
                if !f.blocks[bi].s[i + 1..last].iter().all(|s| harmless(s, x)) { return None }
                // the last use reads t before it writes; its target must not be x
                if let S::Assign(l, _) = &f.blocks[bi].s[last] { if l.count(x) > 0 { return None } }
                Some((t, Ok(x), last))
            })();
            match ok {
                Some((t, Ok(x), last)) => {
                    for j in i + 1..=last { subst_stmt(&mut f.blocks[bi].s[j], t, &E::Var(x)) }
                    f.blocks[bi].s.remove(i);
                    changed = true;
                    continue;
                }
                // a table: every use, in any block, reads the table itself
                Some((t, Err(g), _)) => {
                    f.blocks[bi].s.remove(i);
                    for bl in f.blocks.iter_mut() { for s in bl.s.iter_mut() { subst_stmt(s, t, &g) } if let Some(e) = bl.t.expr_mut() { subst(e, t, &g) } }
                    changed = true;
                    continue;
                }
                None => {}
            }
            i += 1;
        }
    }
    changed
}

/// Within a block, uses a variable instead of its copy.
fn local_copies(f: &mut Func) -> bool {
    let mut changed = false;
    for bi in 0..f.blocks.len() {
        for i in 0..f.blocks[bi].s.len() {
            let S::Assign(E::Var(a), E::Var(c)) = f.blocks[bi].s[i] else { continue };
            if a == c || f.vars[a].cell || f.vars[c].cell { continue }
            // (`c` takes `a`'s name, but stays what it is: `c` may hold more than `a` does, as a Result does its Ok value,
            // which is the same JS value, so a 64-bit `a` does not make `c` 64-bit; pairs.rs infers that when it is)
            if f.vars[a].name.is_some() && !f.vars[a].weak && (f.vars[c].name.is_none() || f.vars[c].weak) && !f.params.contains(&c) { let big = f.vars[c].big; f.vars[c] = f.vars[a].clone(); f.vars[c].big = big }
            let n = f.blocks[bi].s.len();
            let in_arrow = |e: &E| { let mut h = false; e.walk(&mut |x| if matches!(x, E::Arrow(..)) && x.count(a) > 0 { h = true }); h };
            if f.blocks[bi].s.iter().any(|s| sexprs(s).into_iter().any(|e| in_arrow(e))) || f.blocks[bi].t.expr().is_some_and(|e| in_arrow(e)) { continue }
            let mut stop = false;
            for j in i + 1..n {
                if suses(&f.blocks[bi].s[j], a) > 0 { subst_stmt(&mut f.blocks[bi].s[j], a, &E::Var(c)); changed = true }
                if matches!(sdef(&f.blocks[bi].s[j]), Some(v) if v == a || v == c) { stop = true; break }
            }
            if !stop { if let Some(e) = f.blocks[bi].t.expr_mut() { if e.count(a) > 0 { subst(e, a, &E::Var(c)); changed = true } } }
        }
    }
    changed
}

/// `id = t18`, where `t18` is set on several ways (so `copies` leaves it) and never again from the copy on, and `id`
/// is set only there: one variable, `t18` with `id`'s name, and no copy. The copy dominates every use of `id`, and no
/// way from it sets `t18` again, so each use sees what `t18` holds there. Neither may be a cell, nor have another
/// 64-bit mark, nor be set inside an arrow, through a pointer or by `$postinc`.
fn merge_copies(f: &mut Func) -> bool {
    fn reach_from(f: &Func, b0: usize) -> Vec<bool> {
        let mut r = vec![false; f.blocks.len()];
        let mut st = f.blocks[b0].t.succ();
        while let Some(x) = st.pop() { if !std::mem::replace(&mut r[x], true) { st.extend(f.blocks[x].t.succ()) } }
        r
    }
    let n = f.blocks.len();
    if n == 0 { return false }
    let c = counts(f);
    let p = preds(f);
    let order = rpo(f);
    let mut num = vec![usize::MAX; n];
    for (i, x) in order.iter().enumerate() { num[*x] = i }
    let idom = idoms(&order, &num, &p);
    let dom = |a: usize, mut b: usize| -> bool { if num[a] == usize::MAX || num[b] == usize::MAX { return false } loop { if a == b { return true } if b == 0 { return false } b = idom[b] } };
    let mut bad = vec![false; f.vars.len()];
    for v in 0..f.vars.len() { if f.vars[v].cell { bad[v] = true } }
    let mut note = |e: &E, bad: &mut Vec<bool>| e.walk(&mut |x| match x {
        E::Arrow(_, b, _) => for s in b { if let S::Assign(E::Var(v), _) = s { bad[*v] = true } },
        E::Ref(r) => r.walk(&mut |y| if let E::Var(v) = y { bad[*v] = true }),
        E::Call(g, a) if **g == glob("$postinc") => for k in a { k.walk(&mut |y| if let E::Var(v) = y { bad[*v] = true }) },
        _ => {}
    });
    let mut defs: Vec<Vec<(usize, usize)>> = vec![vec![]; f.vars.len()];
    for (bi, bl) in f.blocks.iter().enumerate() {
        for (i, s) in bl.s.iter().enumerate() {
            if let Some(v) = sdef(s) { defs[v].push((bi, i)) }
            for e in arrow_exprs(s) { note(e, &mut bad) }
            if !matches!(s, S::Assign(..) | S::Expr(_) | S::Check(..)) { return false }
        }
        if let Some(e) = bl.t.expr() { note(e, &mut bad) }
    }
    let mut touched = vec![false; f.vars.len()];
    let mut merges: Vec<(usize, usize, V, V)> = vec![];
    for bi in 0..n {
        if num[bi] == usize::MAX { continue }
        for i in 0..f.blocks[bi].s.len() {
            let S::Assign(E::Var(a), E::Var(src)) = f.blocks[bi].s[i] else { continue };
            if a == src || bad[a] || bad[src] || touched[a] || touched[src] || c.defs[a] != 1 || c.defs[src] < 2 || f.params.contains(&a) { continue }
            if f.vars[a].big != f.vars[src].big || f.vars[a].slice != f.vars[src].slice { continue }
            // no way from the copy sets `src` again (in its block after it, or in a block reachable from there)
            let reach = reach_from(f, bi);
            if defs[src].iter().any(|&(bj, k)| reach[bj] || (bj == bi && k > i)) { continue }
            // every use of `a` after the copy, which dominates it
            let ok = f.blocks.iter().enumerate().all(|(bj, bl)| {
                if bj == bi { return !bl.s.iter().take(i).any(|s| suses(s, a) > 0) }
                let used = bl.s.iter().any(|s| suses(s, a) > 0) || bl.t.expr().is_some_and(|e| e.count(a) > 0);
                !used || dom(bi, bj)
            });
            if !ok { continue }
            touched[a] = true; touched[src] = true;
            merges.push((bi, i, a, src));
        }
    }
    if merges.is_empty() { return false }
    // (in reverse, so the statements' indices stay right)
    for &(bi, i, a, src) in merges.iter().rev() {
        f.blocks[bi].s.remove(i);
        for bl in f.blocks.iter_mut() {
            for s in bl.s.iter_mut() { if suses(s, a) > 0 { subst_stmt(s, a, &E::Var(src)) } }
            if let Some(e) = bl.t.expr_mut() { if e.count(a) > 0 { subst(e, a, &E::Var(src)) } }
        }
        if f.vars[a].name.is_some() && (f.vars[src].name.is_none() || f.vars[src].weak) && !f.params.contains(&src) { f.vars[src].name = f.vars[a].name.clone(); f.vars[src].weak = f.vars[a].weak }
    }
    true
}

fn variant_key(g: &E) -> Option<String> { if let E::Mem(c, v) = g { if let E::Glob(c) = &**c { return Some(format!("{c}.{v}")) } } None }
/// Replaces a local object whose fields are only used one by one with separate variables.
fn scalarize(f: &mut Func) -> bool {
    let nv = f.vars.len();
    let mut class: Vec<Option<String>> = vec![None; nv];
    let mut bad = vec![false; nv];
    for p in &f.params { bad[*p] = true }
    for v in 0..nv { if f.vars[v].cell { bad[v] = true } }
    fn scan(e: &E, bad: &mut Vec<bool>, fields: &std::collections::HashMap<String, Vec<String>>, class: &mut Vec<Option<String>>, seen: &mut Vec<(V, String)>) {
        match e {
            E::Mem(o, fl) if matches!(**o, E::Var(_)) => { let E::Var(v) = **o else { unreachable!() }; seen.push((v, fl.clone())) }
            // a pointer to a field needs the object
            E::Ref(p) if matches!(&**p, E::Mem(o, _) if matches!(**o, E::Var(_))) => { p.walk(&mut |x| if let E::Var(v) = x { bad[*v] = true }) }
            E::Call(g, a) if **g == glob("$postinc") => { a[0].walk(&mut |x| if let E::Var(v) = x { bad[*v] = true }) }
            E::Var(v) => bad[*v] = true,
            _ => for k in e.kids() { scan(k, bad, fields, class, seen) },
        }
    }
    let mut seen = vec![];
    for bl in &f.blocks {
        for s in &bl.s {
            match s {
                S::Assign(E::Var(v), E::Call(g, a)) if variant_key(g).is_some_and(|k| f.fields.get(&k).is_some_and(|x| x.len() == a.len()) && class[*v].as_ref().is_none_or(|x| *x == k)) => { class[*v] = variant_key(g); for x in a { scan(x, &mut bad, &f.fields, &mut class, &mut seen) } }
                S::Assign(E::Var(v), E::New(c, a)) if f.fields.contains_key(c) && f.fields[c].len() == a.len() && class[*v].as_ref().is_none_or(|x| x == c) => { class[*v] = Some(c.clone()); for x in a { scan(x, &mut bad, &f.fields, &mut class, &mut seen) } }
                S::Assign(E::Var(v), e) => { bad[*v] = true; scan(e, &mut bad, &f.fields, &mut class, &mut seen) }
                _ => for e in sexprs(s) { scan(e, &mut bad, &f.fields, &mut class, &mut seen) },
            }
        }
        if let Some(e) = bl.t.expr() { scan(e, &mut bad, &f.fields, &mut class, &mut seen) }
    }
    // state that an arrow changes must stay in an object
    let mut note = |e: &E| e.walk(&mut |x| if let E::Arrow(_, b, _) = x { for s in b { if let S::Assign(E::Mem(o, _), _) = s { if let E::Var(v) = **o { bad[v] = true } } } });
    for bl in &f.blocks { for s in &bl.s { for e in sexprs(s) { note(e) } } if let Some(e) = bl.t.expr() { note(e) } }
    for (v, fl) in &seen { if let Some(c) = &class[*v] { if !f.fields[c].contains(fl) && !(fl == "$tag" && f.tags.contains_key(c)) { bad[*v] = true } } }
    let mut map: Vec<Option<Vec<(String, V)>>> = vec![None; nv];
    let mut any = false;
    for v in 0..nv {
        if bad[v] { continue }
        let Some(c) = &class[v] else { continue };
        let fs = f.fields[c].clone();
        let mut m = vec![];
        for x in fs { f.vars.push(VarInfo { name: f.vars[v].name.as_ref().map(|n| format!("{n}_{x}")), weak: true, ..VarInfo::default() }); m.push((x, f.vars.len() - 1)) }
        map[v] = Some(m); any = true;
    }
    if !any { return false }
    let f_tags = f.tags.clone();
    let mut rep = |x: &mut E| { if let E::Mem(o, fl) = x { if let E::Var(v) = **o { if let Some(m) = map.get(v).and_then(|m| m.as_ref()) { *x = match m.iter().find(|y| y.0 == *fl) { Some(y) => E::Var(y.1), None => f_tags[class[v].as_ref().unwrap()].clone() } } } } };
    for bl in f.blocks.iter_mut() {
        let mut out = vec![];
        for mut s in bl.s.drain(..) {
            rewrite(&mut s, &mut rep);
            match s {
                S::Assign(E::Var(v), E::New(_, a) | E::Call(_, a)) if map.get(v).is_some_and(|m| m.is_some()) => {
                    // the arguments may read the old fields, so use temporaries when they do
                    let m = map[v].as_ref().unwrap();
                    let reads_self = a.iter().any(|x| m.iter().any(|y| x.count(y.1) > 0));
                    if reads_self {
                        let base = f.vars.len();
                        for (i, x) in a.into_iter().enumerate() { f.vars.push(VarInfo::default()); out.push(S::Assign(E::Var(base + i), x)) }
                        for (i, y) in m.iter().enumerate() { out.push(S::Assign(E::Var(y.1), E::Var(base + i))) }
                    } else { for (x, y) in a.into_iter().zip(m) { out.push(S::Assign(E::Var(y.1), x)) } }
                }
                s => out.push(s),
            }
        }
        bl.s = out;
        if let Some(e) = bl.t.expr_mut() { e.walk_mut(&mut rep); simp_all(e) }
    }
    true
}

/// `LITn.slice()[i]` read as a value is `LITn[i]`: an element of a fresh copy of a constant table (memchr's byte ranks)
/// without copying the table. Not inside an assignment's target or a pointer (`&LITn.slice()[i]` names a place in the
/// copy, which may be written).
fn table_reads(f: &mut Func) -> bool {
    fn is_copy(a: &E) -> Option<E> {
        if let E::Call(m, k) = a { if k.is_empty() { if let E::Mem(o, g) = &**m { if g == "slice" && matches!(&**o, E::Glob(l) if l.starts_with("LIT")) { return Some((**o).clone()) } } } }
        None
    }
    fn go(e: &mut E, ch: &mut bool) {
        match e {
            E::Ref(_) | E::Arrow(..) => {}
            E::Idx(a, i) => {
                go(i, ch);
                if let Some(t) = is_copy(a) { **a = t; *ch = true } else { go(a, ch) }
            }
            e => for k in e.kids_mut() { go(k, ch) },
        }
    }
    let mut ch = false;
    for bl in f.blocks.iter_mut() {
        for s in bl.s.iter_mut() {
            match s {
                S::Assign(l, e) => { if matches!(l, E::Var(_)) { go(e, &mut ch) } else { for k in l.kids_mut() { if !matches!(k, E::Idx(..)) { go(k, &mut ch) } } go(e, &mut ch) } }
                S::Expr(e) => go(e, &mut ch),
                S::Check(c, m) => { go(c, &mut ch); go(m, &mut ch) }
                _ => {}
            }
        }
        if let Some(e) = bl.t.expr_mut() { go(e, &mut ch) }
    }
    ch
}

/// Small fixed-length typed arrays that are only indexed by constants become one variable per element:
/// `ae = BigUint64Array.of(x, y); .. ae[1] ..`  ->  `ae_0 = x; ae_1 = y; .. ae_1 ..`. A copy `w = v.slice()` copies the
/// variables; an element store keeps the array's conversion (`BigInt.asUintN(64, ..)`, `& 255`, ..); the few places
/// that need the array itself get `T.of(ae_0, ae_1)`. A 64-bit element is then a 64-bit variable, which `pairs` can
/// keep as two 32-bit halves.
fn scalarize_arrays(f: &mut Func) -> bool {
    const TYPES: [&str; 10] = ["BigUint64Array", "BigInt64Array", "Float64Array", "Float32Array", "Uint32Array", "Int32Array", "Uint16Array", "Int16Array", "Uint8Array", "Int8Array"];
    let nv = f.vars.len();
    // (type, length) of each candidate
    let mut shape: Vec<Option<(&'static str, usize)>> = vec![None; nv];
    let mut bad = vec![false; nv];
    for p in &f.params { bad[*p] = true }
    for v in 0..nv { if f.vars[v].cell { bad[v] = true } }
    let ty_of = |g: &E| -> Option<&'static str> { if let E::Glob(t) = g { TYPES.iter().copied().find(|x| x == t) } else { None } };
    let mut set = |shape: &mut Vec<Option<(&'static str, usize)>>, bad: &mut Vec<bool>, v: V, s: (&'static str, usize)| { if s.1 == 0 || s.1 > 4 { bad[v] = true } else if shape[v].is_some_and(|x| x != s) { bad[v] = true } else { shape[v] = Some(s) } };
    // copies between candidates: (to, from)
    let mut copies: Vec<(V, V)> = vec![];
    // every use other than `v[k]` with a constant k, `v[k] = ..`, and `v.slice()`
    fn scan(e: &E, bad: &mut Vec<bool>) {
        match e {
            E::Idx(o, k) if matches!(**o, E::Var(_)) && matches!(**k, E::Num(n) if n >= 0.0 && n.fract() == 0.0) => {}
            E::Call(m, a) if a.is_empty() && matches!(&**m, E::Mem(o, g) if g == "slice" && matches!(**o, E::Var(_))) => {}
            E::Ref(p) => p.walk(&mut |x| if let E::Var(v) = x { bad[*v] = true }),
            E::Arrow(..) => e.walk(&mut |x| if let E::Var(v) = x { bad[*v] = true }),
            E::Var(v) => bad[*v] = true,
            _ => for k in e.kids() { scan(k, bad) },
        }
    }
    for bl in &f.blocks {
        for s in &bl.s {
            match s {
                S::Assign(E::Var(v), E::Call(m, a)) if matches!(&**m, E::Mem(t, g) if g == "of" && ty_of(t).is_some()) => {
                    let E::Mem(t, _) = &**m else { unreachable!() };
                    set(&mut shape, &mut bad, *v, (ty_of(t).unwrap(), a.len()));
                    for x in a { scan(x, &mut bad) }
                }
                S::Assign(E::Var(v), E::New(t, a)) if TYPES.contains(&t.as_str()) && matches!(a.as_slice(), [E::Num(n)] if n.fract() == 0.0) => {
                    let E::Num(n) = a[0] else { unreachable!() };
                    set(&mut shape, &mut bad, *v, (TYPES.iter().copied().find(|x| x == t).unwrap(), n as usize));
                }
                S::Assign(E::Var(v), E::Call(m, a)) if a.is_empty() && matches!(&**m, E::Mem(o, g) if g == "slice" && matches!(**o, E::Var(_))) => {
                    let E::Mem(o, _) = &**m else { unreachable!() }; let E::Var(w) = **o else { unreachable!() };
                    copies.push((*v, w));
                }
                S::Assign(E::Var(v), e) => { bad[*v] = true; scan(e, &mut bad) }
                S::Assign(l @ E::Idx(o, k), e) if matches!(**o, E::Var(_)) => { scan(l, &mut bad); let _ = k; scan(e, &mut bad) }
                _ => for e in sexprs(s) { scan(e, &mut bad) },
            }
        }
        if let Some(e) = bl.t.expr() { scan(e, &mut bad) }
    }
    // constant indexes must be in range
    let mut idx_check = |e: &E, shape: &Vec<Option<(&'static str, usize)>>, bad: &mut Vec<bool>| e.walk(&mut |x| if let E::Idx(o, k) = x { if let (E::Var(v), E::Num(n)) = (&**o, &**k) { if shape[*v].is_none_or(|s| *n as usize >= s.1) { bad[*v] = true } } });
    for bl in &f.blocks { for s in &bl.s { for e in sexprs(s) { idx_check(e, &shape, &mut bad) } } if let Some(e) = bl.t.expr() { idx_check(e, &shape, &mut bad) } }
    // a copy joins its source: both or neither, with the same shape
    loop {
        let mut ch = false;
        for &(v, w) in &copies {
            match (shape[v], shape[w]) {
                (_, None) => if !bad[v] { bad[v] = true; ch = true },
                (None, Some(s)) => { shape[v] = Some(s); ch = true }
                (Some(a), Some(c)) if a != c => { if !bad[v] || !bad[w] { bad[v] = true; bad[w] = true; ch = true } }
                _ => {}
            }
            if bad[v] != bad[w] { bad[v] = true; bad[w] = true; ch = true }
        }
        if !ch { break }
    }
    let mut map: Vec<Option<Vec<V>>> = vec![None; nv];
    let mut any = false;
    for v in 0..nv {
        let Some((t, n)) = shape[v] else { continue };
        if bad[v] { continue }
        let big = match t { "BigUint64Array" => 64, "BigInt64Array" => -64, _ => 0 };
        map[v] = Some((0..n).map(|k| { f.vars.push(VarInfo { name: f.vars[v].name.as_ref().map(|x| format!("{x}_{k}")), weak: true, big, ..VarInfo::default() }); f.vars.len() - 1 }).collect());
        any = true;
    }
    if !any { return false }
    let conv = |t: &str, e: E| -> E {
        let mut x = match t {
            "BigUint64Array" => call("BigInt.asUintN", vec![num(64), e]),
            "BigInt64Array" => call("BigInt.asIntN", vec![num(64), e]),
            "Float32Array" => call("Math.fround", vec![e]),
            "Uint32Array" => bin(">>>", e, num(0)),
            "Int32Array" => bin("|", e, num(0)),
            "Uint16Array" => bin("&", e, num(65535)),
            "Int16Array" => bin(">>", bin("<<", e, num(16)), num(16)),
            "Uint8Array" => bin("&", e, num(255)),
            "Int8Array" => bin(">>", bin("<<", e, num(24)), num(24)),
            _ => e,
        };
        simp(&mut x); x
    };
    let zero = |t: &str| if t.starts_with("Big") { E::Big("0".into()) } else { num(0) };
    let shape2 = shape.clone();
    let mut rep = |x: &mut E| match x {
        E::Idx(o, k) => if let (E::Var(v), E::Num(n)) = (&**o, &**k) { if let Some(m) = &map[*v] { *x = E::Var(m[*n as usize]) } },
        E::Call(mm, a) if a.is_empty() => if let E::Mem(o, g) = &**mm { if let E::Var(v) = **o { if g == "slice" { if let Some(m) = &map[v] { *x = E::Call(b(E::Mem(b(glob(shape2[v].unwrap().0)), "of".into())), m.iter().map(|y| E::Var(*y)).collect()) } } } },
        _ => {}
    };
    for bl in f.blocks.iter_mut() {
        let mut out = vec![];
        for s in bl.s.drain(..) {
            match s {
                S::Assign(E::Var(v), rhs) if map[v].is_some() => {
                    let m = map[v].clone().unwrap(); let t = shape[v].unwrap().0;
                    let parts: Vec<E> = match rhs {
                        E::Call(mm, a) if matches!(&*mm, E::Mem(_, g) if g == "of") => a.into_iter().map(|mut x| { x.walk_mut(&mut rep); simp_all(&mut x); conv(t, x) }).collect(),
                        E::Call(mm, _) => { let E::Mem(o, _) = *mm else { unreachable!() }; let E::Var(w) = *o else { unreachable!() }; map[w].clone().unwrap().into_iter().map(E::Var).collect() }
                        _ => m.iter().map(|_| zero(t)).collect(),
                    };
                    // the new values may read the old ones
                    if parts.iter().any(|x| m.iter().any(|y| x.count(*y) > 0)) {
                        let base = f.vars.len();
                        for (i, x) in parts.into_iter().enumerate() { f.vars.push(VarInfo { big: f.vars[m[0]].big, ..VarInfo::default() }); out.push(S::Assign(E::Var(base + i), x)) }
                        for (i, y) in m.iter().enumerate() { out.push(S::Assign(E::Var(*y), E::Var(base + i))) }
                    } else { for (x, y) in parts.into_iter().zip(&m) { out.push(S::Assign(E::Var(*y), x)) } }
                }
                S::Assign(E::Idx(o, k), mut e) if matches!((&*o, &*k), (E::Var(v), E::Num(_)) if map[*v].is_some()) => {
                    let (E::Var(v), E::Num(n)) = (*o, *k) else { unreachable!() };
                    e.walk_mut(&mut rep); simp_all(&mut e);
                    out.push(S::Assign(E::Var(map[v].as_ref().unwrap()[n as usize]), conv(shape[v].unwrap().0, e)));
                }
                mut s => { rewrite(&mut s, &mut rep); out.push(s) }
            }
        }
        bl.s = out;
        if let Some(e) = bl.t.expr_mut() { e.walk_mut(&mut rep); simp_all(e) }
    }
    true
}

/// `v = c ? x : null; if (v === null) A else B`  ->  `if (c) { v = x; B } else { v = null; A }`
fn thread(f: &mut Func) -> bool {
    let mut changed = false;
    for bi in 0..f.blocks.len() {
        let T::If(E::Bin(op @ ("===" | "!=="), l, r), x, y) = &f.blocks[bi].t else { continue };
        let (op, x, y) = (*op, *x, *y);
        let (E::Var(v), k) = (&**l, &**r) else { continue };
        if !k.is_lit() { continue }
        let (v, k) = (*v, k.clone());
        let Some(S::Assign(E::Var(w), E::Cond(c, p, q))) = f.blocks[bi].s.last() else { continue };
        if *w != v { continue }
        let known = |e: &E| -> Option<bool> { if lit_eq(e, &k) { Some(true) } else if e.is_lit() || matches!(k, E::Null) && never_null(e) { Some(false) } else { None } };
        let (Some(kp), Some(kq)) = (known(p), known(q)) else { continue };
        let (c, p, q) = ((**c).clone(), (**p).clone(), (**q).clone());
        let to = |is: bool| if (op == "===") == is { x } else { y };
        let (tp, tq) = (to(kp), to(kq));
        f.blocks[bi].s.pop();
        let n = f.blocks.len();
        let ps = match p { E::Call(g, a) if *g == glob("$postinc") => vec![S::Assign(E::Var(v), a[0].clone()), S::Assign(a[0].clone(), bin("+", a[0].clone(), num(1)))], p => vec![S::Assign(E::Var(v), p)] };
        f.blocks.push(Blk { s: ps, t: T::Goto(tp) });
        f.blocks.push(Blk { s: vec![S::Assign(E::Var(v), q)], t: T::Goto(tq) });
        f.blocks[bi].t = T::If(c, n, n + 1);
        changed = true;
    }
    changed
}
/// A block that ends by jumping to a small test of a value it just set gets its own copy of the test.
fn tail_test(f: &mut Func, budget: &mut usize) -> bool {
    let mut changed = false;
    // copying a loop header would give the loop two entries
    let n = f.blocks.len();
    let (mut state, mut header) = (vec![0u8; n], vec![false; n]);
    let mut st = vec![(0usize, 0usize)]; state[0] = 1;
    while let Some((x, i)) = st.pop() {
        let su = f.blocks[x].t.succ();
        if i < su.len() { st.push((x, i + 1)); match state[su[i]] { 0 => { state[su[i]] = 1; st.push((su[i], 0)) } 1 => header[su[i]] = true, _ => {} } } else { state[x] = 2 }
    }
    for p in 0..f.blocks.len() {
        if state[p] == 0 { continue }
        if *budget == 0 { break }
        let T::Goto(j) = f.blocks[p].t else { continue };
        if j == p || header[j] || f.blocks[j].s.len() > 2 { continue }
        let T::If(c, ..) = &f.blocks[j].t else { continue };
        if size(c) > 12 || !f.blocks[j].s.iter().all(|s| matches!(s, S::Assign(E::Var(_), e) if !fx(e).throws && size(e) <= 14 && !e.has_arrow())) { continue }
        let Some(S::Assign(E::Var(v), e)) = f.blocks[p].s.last() else { continue };
        if f.vars[*v].cell || !(e.is_lit() || matches!(e, E::Var(_) | E::New(..))) { continue }
        // the test must be about that value
        let mut dep = vec![*v];
        for s in &f.blocks[j].s { if let S::Assign(E::Var(w), e) = s { if dep.iter().any(|d| e.count(*d) > 0) { dep.push(*w) } } }
        if !dep.iter().any(|d| c.count(*d) > 0) { continue }
        let (s, t) = (f.blocks[j].s.clone(), f.blocks[j].t.clone());
        f.blocks[p].s.extend(s);
        f.blocks[p].t = t;
        *budget -= 1;
        // edges have changed, so find the headers again next time
        return true;
    }
    changed
}
/// `new Elem(b, o)`, however it is written: the array and the index
fn elem_parts(e: &E) -> Option<(E, E)> { match e { E::New(c, a) if c == "Elem" && a.len() == 2 => Some((a[0].clone(), a[1].clone())), E::Ref(p) => match &**p { E::Idx(b, o) => Some(((**b).clone(), (**o).clone())), _ => None }, _ => None } }
/// `new Elem(<the bytes of x as a T>, 0)`: (T, x)
fn number_bytes(e: &E) -> Option<(String, E)> {
    let (arr, o) = elem_parts(e)?;
    if o != E::Num(0.0) { return None }
    match &arr {
        E::Call(g, a) if **g == glob("$bytes8") && a.len() == 1 => Some(("BigUint64Array".into(), a[0].clone())),
        E::Call(g, a) if **g == glob("$bits") && a.len() == 2 && a[1] == glob("Uint8Array") => match &a[0] {
            E::Call(h, x) if x.len() == 1 => match &**h { E::Mem(t, m) if m == "of" => match &**t { E::Glob(t) if t_bytes(t) > 0.0 => Some((t.clone(), x[0].clone())), _ => None }, _ => None },
            _ => None,
        },
        _ => None,
    }
}
fn t_bytes(t: &str) -> f64 { match t { "BigUint64Array" | "BigInt64Array" | "Float64Array" => 8.0, "Uint32Array" | "Int32Array" | "Float32Array" => 4.0, "Uint16Array" | "Int16Array" => 2.0, _ => 0.0 } }
fn fill_n(e: &E, n: f64) -> Option<E> { if let E::Call(g, a) = e { if let E::Mem(o, m) = &**g { if m == "slice" { return fill_n(o, n) } if let E::New(c, k) = &**o { if m == "fill" && c == "Uint8Array" && k[0] == E::Num(n) { return Some(a[0].clone()) } } } } None }
fn fill4(e: &E) -> Option<E> { if let E::Call(g, a) = e { if let E::Mem(o, m) = &**g { if m == "slice" { return fill4(o) } if let E::New(c, k) = &**o { if m == "fill" && c == "Uint8Array" && k[0] == E::Num(4.0) { return Some(a[0].clone()) } } } } None }
/// Values that cannot be `null`. Not variables, fields or elements: any of them may hold a `None` (an `Option` or a
/// `ControlFlow` whose empty variant is null), and not `??`, `&&` or `||`, which can give back an operand.
fn never_null(e: &E) -> bool { matches!(e, E::Tag(..)) || matches!(e, E::Call(g, _) if **g == glob("$postinc")) || matches!(e, E::Num(_) | E::Str(_) | E::Bool(_) | E::New(..) | E::Ref(_)) || matches!(e, E::Bin(op, ..) if !matches!(*op, "??" | "&&" | "||")) }

// ---------------------------------------------------------------- facts: conditions known to hold
fn add_fact(fs: &mut Vec<E>, e: &E, truth: bool) {
    match (e, truth) {
        (E::Bin("&&", x, y), true) => { add_fact(fs, x, true); add_fact(fs, y, true) }
        (E::Bin("||", x, y), false) => { add_fact(fs, x, false); add_fact(fs, y, false) }
        (E::Un("!", x), t) => add_fact(fs, x, !t),
        (e, t) => {
            if fx(e).writes || fx(e).throws { return }
            let e = if t { e.clone() } else { let n = not(e.clone()); n };
            if !fs.contains(&e) && fs.len() < 64 { fs.push(e) }
        }
    }
}
fn kill_facts(fs: &mut Vec<E>, s: &S) {
    if let Some(v) = sdef(s) { fs.retain(|e| e.count(v) == 0) }
    if sfx(s).writes { fs.retain(|e| !fx(e).reads) }
}
fn step_facts(fs: &mut Vec<E>, s: &S) {
    kill_facts(fs, s);
    if let S::Check(c, _) = s { add_fact(fs, c, false) }
}
/// Is `e` known true (Some(true)) or false?
fn decide(fs: &[E], e: &E) -> Option<bool> {
    let n = not(e.clone());
    for f in fs {
        if f == e { return Some(true) }
        if *f == n { return Some(false) }
        if let (E::Bin(o1, a, c), E::Bin(o2, x, y)) = (f, e) {
            let flip = |o: &str| match o { "<" => ">", ">" => "<", "<=" => ">=", ">=" => "<=", "===" => "===", "!==" => "!==", _ => "" };
            let o1 = if a == x && c == y { *o1 } else if a == y && c == x { flip(o1) } else { continue };
            let r = match (o1, *o2) {
                ("<", "<=" | "!==") | (">", ">=" | "!==") | ("===", "<=" | ">=") | ("<", "<") | (">", ">") => Some(true),
                ("<", ">" | ">=" | "===") | (">", "<" | "<=" | "===") | ("===", "<" | ">" | "!==") | ("<=", ">") | (">=", "<") => Some(false),
                _ => None,
            };
            if r.is_some() { return r }
        }
    }
    None
}
/// Removes `>>> 0` and `| 0` where a fact shows that no wrapping can happen.
fn unwrap_math(fs: &[E], e: &mut E) -> bool {
    let mut ch = false;
    e.walk_mut(&mut |x| {
        let ok = match &*x {
            E::Bin(w @ (">>>" | "|"), inner, z) if **z == E::Num(0.0) => match &**inner {
                E::Bin(op @ ("+" | "-"), l, r) => {
                    let unsigned = *w == ">>>";
                    let is_u = |e: &E| !matches!(e, E::Num(n) if *n < 0.0);
                    fs.iter().any(|f| {
                        let E::Bin(o, a, c) = f else { return false };
                        // orient the fact so that the left side is `l`
                        let (o, c) = if a == l { (*o, c) } else if c == l { (match *o { "<" => ">", ">" => "<", "<=" => ">=", ">=" => "<=", o => o }, a) } else { return false };
                        match (*op, &**r) {
                            ("+", E::Num(k)) if *k == 1.0 => o == "<" || (o == "<=" && matches!(**c, E::Num(n) if n < if unsigned { 4294967295.0 } else { 2147483647.0 })),
                            ("+", E::Num(k)) if *k > 0.0 => matches!((o, &**c), ("<" | "<=", E::Num(n)) if n + k <= 2147483647.0),
                            ("-", E::Num(k)) if *k > 0.0 => match (o, &**c) {
                                (">", E::Num(n)) => unsigned && n + 1.0 >= *k || !unsigned && *n >= -2147483648.0 + k,
                                (">=", E::Num(n)) => unsigned && n >= k || !unsigned && *n >= -2147483648.0 + k,
                                ("!==", E::Num(n)) => unsigned && *n == 0.0 && *k == 1.0,
                                (">", c) => *k == 1.0 && is_u(c),
                                _ => false,
                            },
                            ("-", r) => unsigned && (o == ">=" || o == ">") && **c == *r,
                            _ => false,
                        }
                    })
                }
                _ => false,
            },
            _ => false,
        };
        if ok { if let E::Bin(_, inner, _) = x { *x = (**inner).clone(); ch = true } }
    });
    ch
}
/// The blocks reachable from the entry in reverse postorder: each before its successors, loops aside.
pub fn rpo(f: &Func) -> Vec<usize> {
    let n = f.blocks.len();
    let (mut seen, mut post) = (vec![false; n], Vec::with_capacity(n));
    // (block, successors still to visit)
    let mut st: Vec<(usize, Vec<usize>)> = vec![(0, f.blocks[0].t.succ())];
    seen[0] = true;
    while let Some((x, rest)) = st.last_mut() {
        if let Some(s) = rest.pop() { if !seen[s] { seen[s] = true; let ss = f.blocks[s].t.succ(); st.push((s, ss)) } }
        else { post.push(*x); st.pop(); }
    }
    post.reverse();
    post
}
fn facts(f: &mut Func) -> bool {
    let n = f.blocks.len();
    let p = preds(f);
    let mut ins: Vec<Option<Vec<E>>> = vec![None; n];
    ins[0] = Some(vec![]);
    let out_to = |f: &Func, b: usize, ins: &Vec<E>, to: usize| -> Vec<E> {
        let mut fs = ins.clone();
        for s in &f.blocks[b].s { step_facts(&mut fs, s) }
        match &f.blocks[b].t {
            T::If(c, x, y) if x != y => { if to == *x { add_fact(&mut fs, c, true) } else { add_fact(&mut fs, c, false) } }
            T::Switch(e, cs, d) => { let hits: Vec<&E> = cs.iter().filter(|c| c.1 == to).map(|c| &c.0).collect(); if hits.len() == 1 && *d != Some(to) && !fx(e).writes { fs.push(bin("===", e.clone(), hits[0].clone())) } }
            _ => {}
        }
        fs
    };
    // to a fixed point: facts found before every predecessor is seen are optimistic, so stopping early is unsound
    let mut settled = false;
    let order = rpo(f);
    for _ in 0..10_000 {
        let mut ch = false;
        for &x in &order {
            if x == 0 || p[x].is_empty() { continue }
            let mut acc: Option<Vec<E>> = None;
            for &q in &p[x] {
                let Some(i) = &ins[q] else { continue };
                let o = out_to(f, q, i, x);
                acc = Some(match acc { None => o, Some(a) => a.into_iter().filter(|e| o.contains(e)).collect() });
            }
            if let Some(a) = acc { if ins[x].as_ref() != Some(&a) { ins[x] = Some(a); ch = true } }
        }
        if !ch { settled = true; break }
    }
    if !settled { return false }
    let mut changed = false;
    for x in 0..n {
        let Some(mut fs) = ins[x].clone() else { continue };
        let mut keep = vec![];
        for mut s in std::mem::take(&mut f.blocks[x].s) {
            match &mut s { S::Assign(l, e) => { for k in l.kids_mut() { changed |= unwrap_math(&fs, k) } changed |= unwrap_math(&fs, e) } s => for e in sexprs_mut(s) { changed |= unwrap_math(&fs, e) } }
            if let S::Check(c, _) = &s { if decide(&fs, c) == Some(false) { changed = true; continue } }
            step_facts(&mut fs, &s);
            keep.push(s);
        }
        f.blocks[x].s = keep;
        if let Some(e) = f.blocks[x].t.expr_mut() { changed |= unwrap_math(&fs, e) }
        if let T::If(c, a, d) = &f.blocks[x].t { if a != d { if let Some(v) = decide(&fs, c) { if !fx(c).writes { f.blocks[x].t = T::Goto(if v { *a } else { *d }); changed = true } } } }
    }
    changed
}

fn known_fields(f: &mut Func) -> bool {
    let (fields, tags) = (f.fields.clone(), f.tags.clone());
    let mut ch = false;
    let mut go = |x: &mut E| {
        let new = if let E::Mem(o, fl) = &*x {
            let (k, a) = match &**o { E::New(c, a) => (Some(c.clone()), a), E::Call(g, a) => (variant_key(g), a), _ => return };
            let Some(k) = k else { return };
            let Some(fs) = fields.get(&k) else { return };
            if fs.len() != a.len() || a.iter().any(|x| { let y = fx(x); y.writes || y.throws }) { return }
            if fl == "$tag" { tags.get(&k).cloned() } else { fs.iter().position(|n| n == fl).map(|i| a[i].clone()) }
        } else { None };
        if let Some(n) = new { *x = n; ch = true }
    };
    for bl in f.blocks.iter_mut() { for s in bl.s.iter_mut() { match s { S::Assign(l, e) if !matches!(l, E::Var(_)) => { for k in l.kids_mut() { k.walk_mut(&mut go) } simp_lhs(l); e.walk_mut(&mut go); simp_all(e) } s => rewrite(s, &mut go) } } if let Some(e) = bl.t.expr_mut() { e.walk_mut(&mut go); simp_all(e) } }
    ch
}

/// `JS_NOOPT=1`: no optimizer passes and no late inlining, to tell a lowering bug from an optimizer bug
pub fn no_opt() -> bool { static N: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *N.get_or_init(|| std::env::var_os("JS_NOOPT").is_some()) }
/// `JS_SKIP=facts,diamonds`: leave out these optimizer passes (for finding which one is at fault)
fn skip(pass: &str) -> bool { static S: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new(); S.get_or_init(|| std::env::var("JS_SKIP").map(|v| v.split(',').map(String::from).collect()).unwrap_or_default()).iter().any(|p| p == pass) }
/// `if ($isErr(v)) return $err(v.e);` (the `?` operator passing an Err on, or `map(..)` of an Err) returns `v` itself:
/// the same Err. Only at a return, where `v` dies with the frame; a Copy Result it came from was cloned when it was
/// read (cg.rs, `read`), so nothing else holds the object.
fn reuse_err(f: &mut Func) -> bool {
    let is_err = |c: &E| -> Option<(V, bool)> { match c {
        E::Call(g, a) if **g == glob("$isErr") && a.len() == 1 => if let E::Var(v) = a[0] { Some((v, true)) } else { None },
        E::Un("!", x) => match &**x { E::Call(g, a) if **g == glob("$isErr") && a.len() == 1 => if let E::Var(v) = a[0] { Some((v, false)) } else { None }, _ => None },
        _ => None,
    } };
    let rewrap = |e: &E, v: V| matches!(e, E::Call(g, a) if (**g == glob("$err") || **g == glob("$errD")) && a.len() == 1 && matches!(&a[0], E::Mem(o, n) if n == "e" && **o == E::Var(v)));
    let fix = |e: &mut E| -> bool {
        let E::Cond(c, x, y) = e else { return false };
        let Some((v, pos)) = is_err(c) else { return false };
        let arm = if pos { x } else { y };
        if rewrap(arm, v) { **arm = E::Var(v); true } else { false }
    };
    let mut preds = vec![0usize; f.blocks.len()];
    for bl in &f.blocks { match &bl.t { T::Goto(k) => preds[*k] += 1, T::If(_, x, y) => { preds[*x] += 1; preds[*y] += 1 } T::Switch(_, cs, d) => { for c in cs { preds[c.1] += 1 } if let Some(d) = d { preds[*d] += 1 } } _ => {} } }
    let mut ch = false;
    for i in 0..f.blocks.len() {
        if let T::Return(Some(e)) = &mut f.blocks[i].t { ch |= fix(e) }
        let T::If(c, x, y) = &f.blocks[i].t else { continue };
        let Some((v, pos)) = is_err(c) else { continue };
        let k = if pos { *x } else { *y };
        if k == i || preds[k] != 1 || !f.blocks[k].s.is_empty() { continue }
        if let T::Return(Some(e)) = &mut f.blocks[k].t { if rewrap(e, v) { *e = E::Var(v); ch = true } }
    }
    ch
}
pub fn optimize(f: &mut Func) {
    if no_opt() { return }
    for bl in f.blocks.iter_mut() { for s in bl.s.iter_mut() { rewrite(s, &mut |_| {}) } }
    let mut budget = 12;
    for _ in 0..40 {
        let mut ch = cleanup(f);
        if !skip("copies") { ch |= copies(f) }
        if !skip("local_copies") { ch |= local_copies(f) }
        if !skip("merge_copies") { ch |= merge_copies(f) }
        if !skip("array_copies") { ch |= array_copies(f) }
        if !skip("table_reads") { ch |= table_reads(f) }
        if !skip("forward") { ch |= forward(f) }
        if !skip("diamonds") { ch |= diamonds(f) }
        if !skip("known_fields") { ch |= known_fields(f) }
        if !skip("scalarize") { ch |= scalarize(f) }
        if !skip("scalarize_arrays") { ch |= scalarize_arrays(f) }
        if !skip("thread") { ch |= thread(f) }
        if !skip("facts") { ch |= facts(f) }
        if !skip("init_blank") { ch |= init_blank(f) }
        if !skip("tail_test") { ch |= tail_test(f, &mut budget) }
        if !skip("uncell") { ch |= uncell(f) }
        if !skip("reuse_err") { ch |= reuse_err(f) }
        // once the rest has nothing left to do: these change the graph's shape, which thread and tail_test look for
        if !ch && !labels() {
            if !skip("sink") { ch |= sink(f) }
            if !skip("shortcircuit") { ch |= shortcircuit(f) }
            // after diamonds has had the tests these join
            if !ch && !skip("hoist_default") { ch |= hoist_default(f) }
        }
        // drop checks that can never fire, and repeated identical checks
        for bl in f.blocks.iter_mut() {
            let n = bl.s.len();
            let mut seen: Vec<E> = vec![];
            let mut keep = vec![];
            for s in bl.s.drain(..) {
                match &s {
                    S::Check(E::Bool(false), _) => continue,
                    // the same test again: only when testing has no effect (`it.next() !== 1` twice is two calls)
                    S::Check(c, _) if fx(c).writes => seen.retain(|k| !fx(k).reads),
                    S::Check(c, _) => { if seen.contains(c) { continue } seen.push(c.clone()) }
                    S::Assign(E::Var(v), _) => seen.retain(|c| c.count(*v) == 0),
                    other => if sfx(other).writes { seen.retain(|c| !fx(c).reads) }
                }
                if let S::Assign(E::Var(_), e) = &s { if fx(e).writes { seen.retain(|c| !fx(c).reads) } }
                keep.push(s);
            }
            bl.s = keep;
            ch |= bl.s.len() != n;
        }
        // (a source map's marker does nothing but stays: it says where a Rust line starts)
        for bl in f.blocks.iter_mut() { let n = bl.s.len(); bl.s.retain(|s| !matches!(s, S::Expr(e) if !is_marker_e(e) && { let x = fx(e); !x.writes && !x.throws })); ch |= bl.s.len() != n; }
        if !ch { break }
    }
    for i in 0..f.blocks.len() {
        let T::If(c, x, y) = &f.blocks[i].t else { continue };
        let ret = |k: usize| match &f.blocks[k] { Blk { s, t: T::Return(Some(e)) } if s.is_empty() => Some(e.clone()), _ => None };
        if let (Some(a), Some(d)) = (ret(*x), ret(*y)) { if size(&a) + size(&d) <= 16 && !matches!(a, E::Cond(..)) && !a.has_arrow() && !d.has_arrow() { let mut e = E::Cond(b(c.clone()), b(a), b(d)); simp_all(&mut e); f.blocks[i].t = T::Return(Some(e)) } }
    }
}
