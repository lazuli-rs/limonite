//! References to plain values whose address is needed (docs/REFERENCES.md).
//!
//! A reference to a plain value (rep.rs `RefVal`), or an `Option` of one, is the value itself in the output. Where the
//! program takes such a reference's address, the reference keeps a pointer beside its value (cg.rs `addr_of`): within
//! one function from where it was made (step 3), and across calls, where a parameter, a return value and the call
//! sites agree to pass the pointer instead of the value (step 4).
//!
//! `defs` says, for one function, where each such local's value comes from. Each pass's functions record what they
//! show (`scan`, beside rcfree.rs's); `plan` decides for the whole program after the pass that finds every function,
//! and every pass after is checked against it. A function called from places nobody can see (turned into a function
//! pointer or a closure, a `dyn`'s method, exported to JS, replaced by the backend, or never compiled from MIR) keeps
//! value form, so its callers need not be known. `JS_REF_REPORT=1` prints the plan; `JS_REF_ADDR=0` keeps only
//! addresses of references made by `&place` in the same function.
use crate::cg::Cx;
use crate::rep::Kind;
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_hir::def_id::DefId;
use rustc_middle::mir::{self, Body, CastKind, Local, Operand, ProjectionElem, Rvalue, StatementKind, TerminatorKind};
use rustc_middle::ty::adjustment::PointerCoercion;
use rustc_middle::ty::{self, Instance, InstanceKind, Ty};

pub fn full() -> bool { std::env::var("JS_REF_ADDR").map_or(true, |v| v != "0") }
pub fn refval<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool { matches!(cx.kind(t), Kind::RefVal(_)) }
/// `JS_OBJ_ADDR=0`: references to objects keep no pointer (docs/ADDRESSES.md step 4 off)
pub fn objects() -> bool { std::env::var("JS_OBJ_ADDR").map_or(true, |v| v != "0") }
/// A reference (`&` or `&mut`, not a Box) to an object that is the value itself in the output: a struct, an array, a
/// class enum. Its address is the object's own, unless it keeps a pointer to where the object sits (docs/ADDRESSES.md)
pub fn refobj<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool { full() && objects() && t.is_ref() && matches!(cx.kind(t), Kind::Ref(i) if cx.ind(i) && !cx.is_slot(i) && cx.sized(i) && !cx.void(i)) }
/// A reference kept as the value it points at: to a plain value, or to an object
pub fn addr_ref<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool { refval(cx, t) || refobj(cx, t) }
/// `Option<&T>` of a plain T: null, or the reference's value (its pointer beside: null, or the pointer)
pub fn opt_ref<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool {
    // (null or the value; or, when the value itself may be null, `Option<&Option<u32>>`, a class: cg.rs `ref_value`)
    full() && matches!(t.kind(), ty::Adt(a, args) if cx.tcx.is_lang_item(a.did(), rustc_attr_ir::LangItem::Option) && args.types().next().is_some_and(|x| addr_ref(cx, x))) && matches!(cx.kind(t), Kind::EnumOpt { .. } | Kind::EnumClass)
}
pub fn refish<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool { addr_ref(cx, t) || opt_ref(cx, t) }

/// Where a local's value comes from, for one assignment
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Def<'tcx> {
    /// a place (`&x`, `&v[i]`, through a pointer that has an address already): can always give a pointer
    Root,
    /// `None`
    Null,
    /// another local of this function (a copy, `&*m`, `Some(m)`, an Option's payload)
    From(Local),
    /// this function's parameter
    Param(usize),
    /// what a call returned (`None`: a callee nobody can follow)
    Call(Option<Instance<'tcx>>),
    /// what a call through a function pointer or a `dyn` method returned
    GCall(Group<'tcx>),
    /// a field of a local struct or tuple of this function (`max_by_key`'s `KeyAndValue { key, value }`)
    FieldOf(Local, rustc_abi::FieldIdx),
    /// anything else: loaded from memory, made some other way
    Other,
}
/// What a call passes for an argument that is a reference to a plain value
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arg { Local(Local), Const, Other }
/// What an operand is, for following it into a call: a whole local, a constant, or something else
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Src { Local(Local), Const, Other }
/// One function's references to plain values: the locals whose address is taken, where each such local's value
/// comes from, and each call's arguments of that kind
pub struct Defs<'tcx> {
    pub seeds: FxHashSet<Local>,
    pub defs: FxHashMap<Local, Vec<Def<'tcx>>>,
    pub args: Vec<(Instance<'tcx>, usize, Arg)>,
    /// each call's arguments of that kind, through a function pointer or a `dyn` method
    pub gargs: Vec<(Group<'tcx>, usize, Arg)>,
    /// local structs and tuples whose fields hold such references: where each field's value comes from
    pub fields: FxHashMap<(Local, rustc_abi::FieldIdx), Vec<FDef>>,
    /// raw pointers to a field (`&raw const (*r).f`), whose address is used: made as a `SubField` of the owner's
    /// pointer (cg.rs `side_ptr`), so their address is the owner's plus the field's offset
    pub raw_fields: FxHashSet<Local>,
    /// tuples built once from their elements (`_t = (a, b)`): what each element is. A `rust-call` call (a closure
    /// called through `Fn*`) passes its arguments as one tuple, which the callee receives untupled.
    pub tuples: FxHashMap<Local, Vec<Src>>,
    /// whether this function's own code (not std's, inlined or not) uses an address: a pointer turned into a number,
    /// ordered, or given to one of core's functions that use its address
    pub addrs: bool,
    /// the types such addresses point to (docs/STORED.md: their objects record where they sit)
    pub addressed: Vec<Ty<'tcx>>,
}
fn src_of<'tcx>(o: &Operand<'tcx>) -> Src {
    match o { Operand::Copy(q) | Operand::Move(q) if q.projection.is_empty() => Src::Local(q.local), Operand::Constant(_) => Src::Const, _ => Src::Other }
}
/// A call's arguments as the callee's parameters number them: a `rust-call` call's last argument, a tuple, untupled
/// (its elements followed back to where the tuple was built, when it was built once from them)
pub fn flat_args<'tcx>(cx: &Cx<'tcx>, body: &Body<'tcx>, tuples: &FxHashMap<Local, Vec<Src>>, func: &Operand<'tcx>, args: &[rustc_span::Spanned<Operand<'tcx>>]) -> Vec<(Ty<'tcx>, Src)> {
    let tcx = cx.tcx;
    let abi = match func.ty(&body.local_decls, tcx).kind() { ty::FnDef(d, _) => tcx.fn_sig(*d).skip_binder().abi(), ty::FnPtr(_, h) => h.abi(), _ => rustc_abi::ExternAbi::Rust };
    let mut out = vec![];
    for (i, a) in args.iter().enumerate() {
        let t = a.node.ty(&body.local_decls, tcx);
        if abi == rustc_abi::ExternAbi::RustCall && i + 1 == args.len() {
            if let ty::Tuple(ts) = t.kind() {
                let elems = match src_of(&a.node) { Src::Local(q) => tuples.get(&q), _ => None };
                for (k, x) in ts.iter().enumerate() { out.push((x, elems.and_then(|e| e.get(k).copied()).unwrap_or(Src::Other))) }
                continue;
            }
        }
        out.push((t, src_of(&a.node)));
    }
    out
}
/// Whether a place's address agrees with every other address the program can compute: a local, a field of a local
/// object, an element of an array, or what a pointer points at as it stands. Not a field (or an enum's payload) reached
/// through a pointer or an index: that object may be an element of an array, and an object's address in the output
/// is its own, not its position in the array (ROADMAP.md, `pending/objaddr.rs`), so the address would be wrong where
/// today it is refused loudly. Slab's `key_of` over its `Entry` objects is such a case.
fn consistent_place<'tcx>(q: &mir::Place<'tcx>) -> bool {
    let mut through = false;
    for (i, e) in q.projection.iter().enumerate() {
        match e {
            ProjectionElem::Deref => { if i != 0 { return false } through = true }
            ProjectionElem::Index(_) | ProjectionElem::ConstantIndex { .. } | ProjectionElem::Subslice { .. } => through = true,
            ProjectionElem::Field(..) | ProjectionElem::Downcast(..) => if through { return false },
            _ => {}
        }
    }
    true
}
/// A constant that is all zero bits: `None` of an `Option<&T>`
pub fn is_null_const<'tcx>(cx: &Cx<'tcx>, c: &mir::ConstOperand<'tcx>) -> bool {
    match c.const_.eval(cx.tcx, cx.env, c.span) { Ok(mir::ConstValue::Scalar(mir::interpret::Scalar::Int(i))) => i.is_null(), _ => false }
}
/// The callee of a call that calls one function body directly (not an intrinsic, shim or function pointer)
pub fn callee<'tcx>(cx: &Cx<'tcx>, body: &Body<'tcx>, func: &Operand<'tcx>) -> Option<Instance<'tcx>> {
    let tcx = cx.tcx;
    match func.ty(&body.local_decls, tcx).kind() {
        ty::FnDef(d, a) => Instance::try_resolve(tcx, cx.env, *d, tcx.instantiate_bound_regions_with_erased(*a)).ok().flatten().filter(|i| matches!(i.def, InstanceKind::Item(_))),
        _ => None,
    }
}
pub fn defs<'tcx>(cx: &Cx<'tcx>, body: &Body<'tcx>) -> Defs<'tcx> {
    let full = full();
    let ty = |l: Local| body.local_decls[l].ty;
    let rf = |l: Local| refish(cx, ty(l));
    let whole = |o: &Operand<'tcx>| match o { Operand::Copy(q) | Operand::Move(q) if q.projection.is_empty() => Some(q.local), _ => None };
    let mut out = Defs { seeds: Default::default(), defs: Default::default(), args: vec![], gargs: vec![], fields: Default::default(), raw_fields: Default::default(), tuples: Default::default(), addrs: false, addressed: vec![] };
    // (a raw pointer to a field, and the reference its owner is reached through, if any)
    let mut raw_candidates: Vec<(Local, Option<Local>, bool)> = vec![];
    let aggs = if full { agg_fields(cx, body) } else { Default::default() };
    // tuples built once, from their elements (a second assignment, or one in pieces, makes the tuple unknown)
    let mut twice: FxHashSet<Local> = Default::default();
    for bl in body.basic_blocks.iter() {
        for st in &bl.statements {
            let StatementKind::Assign(a) = &st.kind else { continue };
            let (p, r) = &**a;
            if !matches!(body.local_decls[p.local].ty.kind(), ty::Tuple(_)) { continue }
            match r {
                Rvalue::Aggregate(k, ops) if p.projection.is_empty() && matches!(**k, mir::AggregateKind::Tuple) && !twice.contains(&p.local) => {
                    if out.tuples.insert(p.local, ops.iter().map(src_of).collect()).is_some() { twice.insert(p.local); }
                }
                _ => { twice.insert(p.local); }
            }
        }
    }
    for l in &twice { out.tuples.remove(l); }
    // (reference, the raw pointer made from it): a seed only if that pointer's address is used (`read_only`)
    let mut candidates: Vec<(Local, Local, bool)> = vec![];
    // whether a statement is std's own code (core, alloc, std, hashbrown): inlined from it, or expanded from one of
    // its macros (`thread_local!`'s accessor), or not
    let std_at = |si: &mir::SourceInfo| {
        si.scope.inlined_instance(&body.source_scopes).map_or_else(|| in_std(cx, body.source.def_id()), |i| in_std(cx, i.def_id()))
            || si.span.macro_backtrace().any(|e| e.macro_def_id.is_some_and(|d| in_std(cx, d)))
    };
    {
        let ptr = |o: &Operand<'tcx>| o.ty(&body.local_decls, cx.tcx).is_any_ptr();
        for bl in body.basic_blocks.iter() {
            for st in &bl.statements {
                let StatementKind::Assign(a) = &st.kind else { continue };
                let uses = match &a.1 {
                    Rvalue::Cast(CastKind::PointerExposeProvenance, ..) => true,
                    Rvalue::Cast(CastKind::Transmute, o, to) => to.is_integral() && ptr(o),
                    Rvalue::BinaryOp(mir::BinOp::Lt | mir::BinOp::Le | mir::BinOp::Gt | mir::BinOp::Ge | mir::BinOp::Cmp, ops) => ptr(&ops.0),
                    _ => false,
                };
                if uses && !std_at(&st.source_info) {
                    out.addrs = true;
                    let o = match &a.1 { Rvalue::Cast(_, o, _) => Some(o), Rvalue::BinaryOp(_, ops) => Some(&ops.0), _ => None };
                    if let Some(t) = o.and_then(|o| o.ty(&body.local_decls, cx.tcx).builtin_deref(true)) { out.addressed.push(t) }
                }
                // (a pointer to numbers cast to a pointer to a struct, in the program's own function, inlined from std's
                // `cast` or not: `container_of`, the struct around a field found from the field's pointer)
                if let Rvalue::Cast(CastKind::PtrToPtr, o, to) = &a.1 {
                    let from = o.ty(&body.local_decls, cx.tcx);
                    if !in_std(cx, body.source.def_id()) && from.builtin_deref(true).is_some_and(|f| f.is_numeric()) && to.builtin_deref(true).is_some_and(|t| t.is_adt() && t.ty_adt_def().is_some_and(|d| d.is_struct())) { out.addrs = true }
                }
            }
            let t = bl.terminator();
            if let TerminatorKind::Call { func, args, .. } = &t.kind {
                if let ty::FnDef(d, _) = func.ty(&body.local_decls, cx.tcx).kind() {
                    if addr_fn(cx.tcx.item_name(*d).as_str()) && args.iter().any(|a| ptr(&a.node)) && !std_at(&t.source_info) {
                        out.addrs = true;
                        for a in args.iter() { if let Some(p) = a.node.ty(&body.local_decls, cx.tcx).builtin_deref(true) { out.addressed.push(p.builtin_deref(true).filter(|_| p.is_ref()).unwrap_or(p)) } }
                    }
                }
            }
        }
    }
    // (a body that receives its untupled arguments as one tuple, `spread_arg`: its parameters aren't numbered as its
    // callers' arguments, so they are followed no further)
    for i in 1..=body.arg_count { let l = Local::from_usize(i); if rf(l) { out.defs.entry(l).or_default().push(if body.spread_arg.is_some() { Def::Other } else { Def::Param(i - 1) }) } }
    for bl in body.basic_blocks.iter() {
        for st in &bl.statements {
            let StatementKind::Assign(a) = &st.kind else { continue };
            let (p, r) = &**a;
            // where an address is taken: `r as *const T`, `&raw const *r`
            let made = match r {
                Rvalue::Cast(_, o, to) if to.is_raw_ptr() => whole(o).filter(|q| addr_ref(cx, ty(*q))),
                Rvalue::RawPtr(_, q) if q.projection.len() == 1 && matches!(q.projection[0], ProjectionElem::Deref) && addr_ref(cx, ty(q.local)) => Some(q.local),
                _ => None,
            };
            if let Some(q) = made { if p.projection.is_empty() && full { candidates.push((q, p.local, std_at(&st.source_info))) } else { out.seeds.insert(q); } }
            if let Some(fs) = aggs.get(&p.local) { agg_assign(&mut out.fields, &aggs, p, r, fs) }
            if let (true, true, Rvalue::RawPtr(_, q)) = (full && objects(), p.projection.is_empty(), r) {
                if matches!(q.projection.last(), Some(ProjectionElem::Field(..))) {
                    let through = matches!(q.projection.first(), Some(ProjectionElem::Deref)) && refobj(cx, ty(q.local)) && q.projection[1..].iter().all(|e| matches!(e, ProjectionElem::Field(..) | ProjectionElem::Downcast(..)));
                    raw_candidates.push((p.local, through.then_some(q.local), std_at(&st.source_info)));
                }
            }
            // (borrowed: its fields may change behind the borrow)
            if let Rvalue::Ref(_, _, q) | Rvalue::RawPtr(_, q) = r { if let Some(fs) = aggs.get(&q.local) { for f in fs { out.fields.entry((q.local, *f)).or_default().push(FDef::Other) } } }
            if !(p.projection.is_empty() && rf(p.local)) { continue }
            let d = match r {
                Rvalue::Ref(_, _, q) => match q.projection.iter().position(|e| matches!(e, ProjectionElem::Deref)) {
                    // (with objects' addresses, a field reached through a pointer or an index is a `SubField` of its
                    // owner's pointer, cg.rs `side_ptr`; without, its address wouldn't agree, so it stays refused)
                    _ if full && !objects() && !consistent_place(q) => Def::Other,
                    None => Def::Root,
                    Some(0) if rf(q.local) => if full && (q.projection.len() == 1 || objects() && fields_then_elem(cx, &q.projection[1..])) { Def::From(q.local) } else { Def::Other },
                    // through a pointer that has an address already (`&mut`, raw, a reference to an object)
                    Some(0) => Def::Root,
                    Some(_) => Def::Other,
                },
                _ if !full => Def::Other,
                Rvalue::Use(o, _) => match o {
                    Operand::Constant(c) if opt_ref(cx, ty(p.local)) && is_null_const(cx, c) => Def::Null,
                    // a constant reference: its place is one cell per constant (cg.rs `const_ptr`)
                    Operand::Constant(_) if addr_ref(cx, ty(p.local)) => Def::Root,
                    Operand::Copy(q) | Operand::Move(q) if q.projection.is_empty() && rf(q.local) => Def::From(q.local),
                    // a field of a local struct or tuple
                    Operand::Copy(q) | Operand::Move(q) if matches!(q.projection.as_slice(), [ProjectionElem::Field(f, _)] if aggs.get(&q.local).is_some_and(|fs| fs.contains(f))) => {
                        let ProjectionElem::Field(f, _) = q.projection[0] else { unreachable!() };
                        Def::FieldOf(q.local, f)
                    }
                    // an Option's payload: `(o as Some).0`
                    Operand::Copy(q) | Operand::Move(q) if q.projection.len() == 2 && matches!(q.projection[0], ProjectionElem::Downcast(..)) && matches!(q.projection[1], ProjectionElem::Field(f, _) if f.as_usize() == 0) && opt_ref(cx, ty(q.local)) => Def::From(q.local),
                    _ => Def::Other,
                },
                Rvalue::Aggregate(k, ops) if opt_ref(cx, ty(p.local)) => match (&**k, ops.len()) {
                    (mir::AggregateKind::Adt(..), 0) => Def::Null,
                    (mir::AggregateKind::Adt(..), 1) => match whole(&ops[rustc_abi::FieldIdx::from_usize(0)]) { Some(b) if rf(b) => Def::From(b), _ => Def::Other },
                    _ => Def::Other,
                },
                _ => Def::Other,
            };
            out.defs.entry(p.local).or_default().push(d);
        }
        if let TerminatorKind::Call { func, args, destination, .. } = &bl.terminator().kind {
            let c = if full { callee(cx, body, func) } else { None };
            let g = if full && c.is_none() { group_of_call(cx, body, func) } else { None };
            if c.is_some() || g.is_some() {
                for (i, (t, a)) in flat_args(cx, body, &out.tuples, func, args).into_iter().enumerate() {
                    if !refish(cx, t) { continue }
                    let src = match a { Src::Const if addr_ref(cx, t) => Arg::Const, Src::Local(q) if rf(q) => Arg::Local(q), _ => Arg::Other };
                    if let Some(c) = c { out.args.push((c, i, src)) } else if let Some(g) = g { out.gargs.push((g, i, src)) }
                }
            }
            if destination.projection.is_empty() && rf(destination.local) { out.defs.entry(destination.local).or_default().push(match g { Some(g) => Def::GCall(g), None => Def::Call(c) }) }
            if let Some(fs) = aggs.get(&destination.local) { for f in fs { out.fields.entry((destination.local, *f)).or_default().push(FDef::Other) } }
        }
    }
    // (a pointer made from a reference to an object needs no address to be compared with `==`: rt.js `$peq` tells
    // objects and their elements' pointers apart without one. One made from a reference to a plain value does: its
    // `Copied` refuses to be compared)
    let (ro, ro_eq) = read_only(cx, body);
    // (made in std's own code, inlined here or not, only what uses an address itself: std's own raw pointers are
    // passed around and stored everywhere, and following them all would change every program's output for nothing)
    let pos = if candidates.iter().any(|c| c.2) || raw_candidates.iter().any(|c| c.2) { positive(cx, body) } else { Default::default() };
    let used = |ptr: &Local, std: bool| if std { pos.contains(ptr) } else { !ro_eq.contains(ptr) };
    for (q, ptr, std) in candidates { if if refobj(cx, ty(q)) { used(&ptr, std) } else { !ro.contains(&ptr) } { out.seeds.insert(q); } }
    // (in a function that uses addresses itself, or finds a struct from a field's pointer, every raw pointer to a field
    // knows its owner and offset: `container_of` walks from it by bytes)
    let local = out.addrs;
    for (ptr, owner, std) in raw_candidates { if used(&ptr, std) || local && !std { out.raw_fields.insert(ptr); if let Some(o) = owner { out.seeds.insert(o); } } }
    out
}

/// Fields (`(*r).a.b`), or an element of an array that is a field (`(*r).a.xs[i]`): a place whose pointer is made from
/// the owner's (cg.rs `side_ptr`; an array field's, `arr_field`)
fn fields_then_elem<'tcx>(cx: &Cx<'tcx>, ps: &[mir::PlaceElem<'tcx>]) -> bool {
    let fields = |ps: &[mir::PlaceElem<'tcx>]| ps.iter().all(|e| matches!(e, ProjectionElem::Field(..) | ProjectionElem::Downcast(..)));
    match ps.split_last() {
        Some((ProjectionElem::Index(_) | ProjectionElem::ConstantIndex { .. }, rest)) => fields(rest) && matches!(rest.last(), Some(ProjectionElem::Field(_, t)) if matches!(cx.kind(*t), Kind::Arr(..))),
        _ => fields(ps),
    }
}
/// Where a field of a local struct or tuple comes from
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FDef { Local(Local), Field(Local, rustc_abi::FieldIdx), Root, Other }
/// Locals of a struct or tuple type with fields holding references of this kind: those fields
fn agg_fields<'tcx>(cx: &Cx<'tcx>, body: &Body<'tcx>) -> FxHashMap<Local, Vec<rustc_abi::FieldIdx>> {
    let mut out = FxHashMap::default();
    for (l, d) in body.local_decls.iter_enumerated() {
        let tys: Vec<Ty<'tcx>> = match d.ty.kind() {
            ty::Tuple(ts) => ts.iter().collect(),
            ty::Adt(a, args) if a.is_struct() => a.non_enum_variant().fields.iter().map(|f| cx.tcx.normalize_erasing_regions(cx.env, f.ty(cx.tcx, *args))).collect(),
            _ => continue,
        };
        let fs: Vec<rustc_abi::FieldIdx> = tys.iter().enumerate().filter(|(_, t)| refish(cx, **t)).map(|(i, _)| rustc_abi::FieldIdx::from_usize(i)).collect();
        if !fs.is_empty() && l.as_usize() > body.arg_count { out.insert(l, fs); }
    }
    out
}
/// An assignment to (a field of) such a local: where its fields' values come from
fn agg_assign<'tcx>(out: &mut FxHashMap<(Local, rustc_abi::FieldIdx), Vec<FDef>>, aggs: &FxHashMap<Local, Vec<rustc_abi::FieldIdx>>, p: &mir::Place<'tcx>, r: &Rvalue<'tcx>, fs: &[rustc_abi::FieldIdx]) {
    let of = |o: &Operand<'tcx>| match src_of(o) { Src::Local(q) => FDef::Local(q), Src::Const => FDef::Root, Src::Other => FDef::Other };
    match (p.projection.as_slice(), r) {
        ([], Rvalue::Aggregate(k, ops)) if matches!(**k, mir::AggregateKind::Tuple | mir::AggregateKind::Adt(..)) => for f in fs { out.entry((p.local, *f)).or_default().push(ops.get(*f).map_or(FDef::Other, of)) },
        ([], Rvalue::Use(Operand::Copy(q) | Operand::Move(q), _)) if q.projection.is_empty() && aggs.get(&q.local).is_some_and(|g| g == fs) => for f in fs { out.entry((p.local, *f)).or_default().push(FDef::Field(q.local, *f)) },
        ([ProjectionElem::Field(f, _)], Rvalue::Use(o, _)) if fs.contains(f) => out.entry((p.local, *f)).or_default().push(of(o)),
        // (another field: these keep what they had)
        ([ProjectionElem::Field(f, _)], _) if !fs.contains(f) => {}
        _ => for f in fs { out.entry((p.local, *f)).or_default().push(FDef::Other) },
    }
}

/// core's functions that use a pointer's address: given one, it is used
fn addr_fn(n: &str) -> bool {
    matches!(n, "addr" | "expose_provenance" | "offset_from" | "offset_from_unsigned" | "byte_offset_from" | "byte_offset_from_unsigned" | "ptr_offset_from" | "ptr_offset_from_unsigned" | "ptr_guaranteed_cmp" | "cmp" | "partial_cmp" | "lt" | "le" | "gt" | "ge" | "hash" | "max" | "min")
}
/// Whether a function is std's own (core, alloc, std, hashbrown)
fn in_std<'tcx>(cx: &Cx<'tcx>, d: DefId) -> bool { matches!(cx.tcx.crate_name(d.krate).as_str(), "core" | "alloc" | "std" | "hashbrown") }
/// Raw pointer locals whose address this function itself uses: turned into a number, ordered, `offset_from`, or given
/// to core's methods that do (`addr`, comparisons, `hash`); and those whose copies, casts or offsets are
fn positive<'tcx>(cx: &Cx<'tcx>, body: &Body<'tcx>) -> FxHashSet<Local> {
    let tcx = cx.tcx;
    let whole = |o: &Operand<'tcx>| match o { Operand::Copy(q) | Operand::Move(q) if q.projection.is_empty() => Some(q.local), _ => None };
    let mut used: FxHashSet<Local> = Default::default();
    let mut from: Vec<(Local, Local)> = vec![];
    for bl in body.basic_blocks.iter() {
        for st in &bl.statements {
            let StatementKind::Assign(a) = &st.kind else { continue };
            let (p, r) = &**a;
            match r {
                Rvalue::Cast(CastKind::PointerExposeProvenance, o, _) => used.extend(whole(o)),
                Rvalue::Cast(CastKind::Transmute, o, to) if to.is_integral() => used.extend(whole(o)),
                Rvalue::Cast(CastKind::PtrToPtr | CastKind::Transmute, o, _) | Rvalue::Use(o, _) => if let (true, Some(q)) = (p.projection.is_empty(), whole(o)) { from.push((p.local, q)) },
                Rvalue::BinaryOp(mir::BinOp::Lt | mir::BinOp::Le | mir::BinOp::Gt | mir::BinOp::Ge | mir::BinOp::Cmp, ops) => { used.extend(whole(&ops.0)); used.extend(whole(&ops.1)) }
                Rvalue::BinaryOp(mir::BinOp::Offset, ops) => if let (true, Some(q)) = (p.projection.is_empty(), whole(&ops.0)) { from.push((p.local, q)) },
                _ => {}
            }
        }
        if let TerminatorKind::Call { func, args, .. } = &bl.terminator().kind {
            if let ty::FnDef(d, _) = func.ty(&body.local_decls, tcx).kind() {
                if addr_fn(tcx.item_name(*d).as_str()) {
                    for a in args { used.extend(whole(&a.node)) }
                }
            }
        }
    }
    loop {
        let more: Vec<Local> = from.iter().filter(|(d, s)| used.contains(d) && !used.contains(s)).map(|x| x.1).collect();
        if more.is_empty() { break }
        used.extend(more);
    }
    used
}

/// Raw pointer locals whose address is never used: only read through (`*p`), or cast into other such locals (std's
/// `transmute_copy` reads a value through a cast pointer that way). A reference made into one needs no address: its
/// value can be read through a copy of it. And those whose address is used only to be compared with `==` or `!=`.
fn read_only<'tcx>(cx: &Cx<'tcx>, body: &Body<'tcx>) -> (FxHashSet<Local>, FxHashSet<Local>) {
    use mir::visit::{PlaceContext, Visitor};
    // (local, a cast of it into another local; and pointers given to std's functions that use no address, which
    // count as unused for pointers to objects: `copy_nonoverlapping`, `NonNull::new`)
    struct V<'a, 'tcx> { cx: &'a Cx<'tcx>, body: &'a Body<'tcx>, bad: FxHashSet<Local>, casts: Vec<(Local, Local)>, eq: FxHashSet<Local>, std_args: FxHashSet<Local> }
    impl<'a, 'tcx> Visitor<'tcx> for V<'a, 'tcx> {
        fn visit_terminator(&mut self, t: &mir::Terminator<'tcx>, l: mir::Location) {
            if let TerminatorKind::Call { func, args, destination, .. } = &t.kind {
                if let ty::FnDef(d, _) = func.ty(&self.body.local_decls, self.cx.tcx).kind() {
                    if in_std(self.cx, *d) && !addr_fn(self.cx.tcx.item_name(*d).as_str()) {
                        for a in args { if let Operand::Copy(q) | Operand::Move(q) = &a.node { if q.projection.is_empty() { self.std_args.insert(q.local); continue } } self.visit_operand(&a.node, l) }
                        self.visit_place(destination, PlaceContext::MutatingUse(mir::visit::MutatingUseContext::Call), l);
                        return
                    }
                }
            }
            self.super_terminator(t, l)
        }
        fn visit_assign(&mut self, p: &mir::Place<'tcx>, r: &Rvalue<'tcx>, l: mir::Location) {
            if let (true, Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(q) | Operand::Move(q), _)) = (p.projection.is_empty(), r) {
                if q.projection.is_empty() { self.casts.push((q.local, p.local)); return }
            }
            if let Rvalue::BinaryOp(mir::BinOp::Eq | mir::BinOp::Ne, ops) = r {
                let whole = |o: &Operand<'tcx>| match o { Operand::Copy(q) | Operand::Move(q) if q.projection.is_empty() => Some(q.local), _ => None };
                if let (Some(a), Some(b)) = (whole(&ops.0), whole(&ops.1)) { self.eq.insert(a); self.eq.insert(b); self.visit_place(p, PlaceContext::MutatingUse(mir::visit::MutatingUseContext::Store), l); return }
            }
            self.super_assign(p, r, l)
        }
        fn visit_place(&mut self, p: &mir::Place<'tcx>, c: PlaceContext, _: mir::Location) {
            // (read or written through: the pointee's place, not the pointer's address)
            // (or borrowed through, `&*p`: a reference made that way keeps a pointer of its own if its address is used,
            // from the place, cg.rs `side_ptr`)
            let read_through = matches!(p.projection.first(), Some(ProjectionElem::Deref)) && matches!(c, PlaceContext::NonMutatingUse(mir::visit::NonMutatingUseContext::Copy | mir::visit::NonMutatingUseContext::Move | mir::visit::NonMutatingUseContext::Inspect | mir::visit::NonMutatingUseContext::SharedBorrow | mir::visit::NonMutatingUseContext::FakeBorrow | mir::visit::NonMutatingUseContext::RawBorrow) | PlaceContext::MutatingUse(mir::visit::MutatingUseContext::Store | mir::visit::MutatingUseContext::SetDiscriminant | mir::visit::MutatingUseContext::Drop | mir::visit::MutatingUseContext::Borrow | mir::visit::MutatingUseContext::RawBorrow));
            let defined = p.projection.is_empty() && matches!(c, PlaceContext::MutatingUse(mir::visit::MutatingUseContext::Store) | PlaceContext::NonUse(_));
            if !read_through && !defined { self.bad.insert(p.local); }
        }
    }
    let mut v = V { cx, body, bad: Default::default(), casts: vec![], eq: Default::default(), std_args: Default::default() };
    v.visit_body(body);
    // (the return place leaves the function, though no statement uses it)
    v.bad.insert(mir::RETURN_PLACE);
    // a pointer whose cast is used is used too
    let close = |bad: &mut FxHashSet<Local>| loop {
        let more: Vec<Local> = v.casts.iter().filter(|(a, b)| bad.contains(b) && !bad.contains(a)).map(|x| x.0).collect();
        if more.is_empty() { break }
        bad.extend(more);
    };
    let mut eq_ok = v.bad.clone();
    close(&mut eq_ok);
    let mut strict: FxHashSet<Local> = v.bad.iter().chain(v.eq.iter()).chain(v.std_args.iter()).copied().collect();
    close(&mut strict);
    let all = || (0..body.local_decls.len()).map(Local::from_usize);
    (all().filter(|l| !strict.contains(l)).collect(), all().filter(|l| !eq_ok.contains(l)).collect())
}

/// Within one function only: what keeps a pointer beside it, when there is no whole-program plan (step 3)
pub fn local_side<'tcx>(d: &Defs<'tcx>) -> FxHashSet<Local> {
    let mut need: FxHashSet<Local> = Default::default();
    let mut todo: Vec<Local> = d.seeds.iter().copied().collect();
    while let Some(l) = todo.pop() {
        if !need.insert(l) { continue }
        for x in d.defs.get(&l).map(|v| v.as_slice()).unwrap_or(&[]) { if let Def::From(m) = x { todo.push(*m) } }
    }
    loop {
        let bad: Vec<Local> = need.iter().copied().filter(|l| match d.defs.get(l) {
            Some(ds) if !ds.is_empty() => ds.iter().any(|x| match x { Def::Root | Def::Null => false, Def::From(m) => !need.contains(m), _ => true }),
            _ => true,
        }).collect();
        if bad.is_empty() { break }
        for l in bad { need.remove(&l); }
    }
    need
}

// ---- the whole program

/// A place a reference to a plain value can be: a local of a function instance, a parameter, a return value
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Node<'tcx> { Local(Instance<'tcx>, Local), Param(Instance<'tcx>, usize), Ret(Instance<'tcx>), GParam(Group<'tcx>, usize), GRet(Group<'tcx>), Field(Instance<'tcx>, Local, rustc_abi::FieldIdx) }

// ---- function pointers and `dyn` methods (docs/ADDRESSES.md step 5)

/// Functions called through one door, which therefore share one form: every function made into a pointer of one type,
/// or every implementation of one trait method for the types made into a `dyn` (by its parameters after the receiver)
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Group<'tcx> { FnPtr(&'tcx ty::List<Ty<'tcx>>), Method(DefId, &'tcx ty::List<Ty<'tcx>>) }
fn erased_sig<'tcx>(cx: &Cx<'tcx>, s: ty::PolyFnSig<'tcx>) -> ty::FnSig<'tcx> {
    let tcx = cx.tcx;
    tcx.instantiate_bound_regions_with_erased(tcx.normalize_erasing_regions(cx.env, ty::Unnormalized::new_wip(tcx.erase_and_anonymize_regions(s))))
}
fn inst_sig<'tcx>(cx: &Cx<'tcx>, i: Instance<'tcx>) -> ty::FnSig<'tcx> { erased_sig(cx, cx.tcx.fn_sig(i.def_id()).instantiate(cx.tcx, i.args).skip_norm_wip()) }
/// A function-pointer type's group (Rust's ABI only: another ABI's pointer may come from outside)
pub fn fn_ptr_group<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> Option<Group<'tcx>> {
    if !(full() && matches!(t.kind(), ty::FnPtr(..))) { return None }
    let s = erased_sig(cx, t.fn_sig(cx.tcx));
    (s.abi() == rustc_abi::ExternAbi::Rust).then_some(Group::FnPtr(s.inputs_and_output))
}
fn method_group<'tcx>(cx: &Cx<'tcx>, item: DefId, s: ty::FnSig<'tcx>) -> Group<'tcx> { Group::Method(item, cx.tcx.mk_type_list(&s.inputs_and_output[1..])) }
/// A virtual call's group: the trait method, by its parameters after the receiver
pub fn virtual_group<'tcx>(cx: &Cx<'tcx>, i: Instance<'tcx>) -> Option<Group<'tcx>> {
    match i.def { InstanceKind::Virtual(d, _) if full() => Some(method_group(cx, d, inst_sig(cx, i))), _ => None }
}
/// The group of a call that no body is called for directly: through a function pointer, or a `dyn` method
pub fn group_of_call<'tcx>(cx: &Cx<'tcx>, body: &Body<'tcx>, func: &Operand<'tcx>) -> Option<Group<'tcx>> {
    let tcx = cx.tcx;
    let t = func.ty(&body.local_decls, tcx);
    match t.kind() {
        ty::FnPtr(..) => fn_ptr_group(cx, t),
        ty::FnDef(d, a) => Instance::try_resolve(tcx, cx.env, *d, tcx.instantiate_bound_regions_with_erased(*a)).ok().flatten().and_then(|i| virtual_group(cx, i)),
        _ => None,
    }
}
/// The trait method an instance implements for a type made into a `dyn`: the group its virtual calls are in
fn member_group<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>, i: Instance<'tcx>) -> Option<Group<'tcx>> {
    let tcx = cx.tcx;
    let d = i.def_id();
    let (item, self_ty) = if let Some(imp) = tcx.trait_impl_of_assoc(d) {
        (tcx.associated_item(d).trait_item_def_id()?, tcx.impl_trait_ref(imp).instantiate(tcx, i.args).skip_norm_wip().self_ty())
    } else if tcx.trait_of_assoc(d).is_some() { (d, i.args.types().next()?) } else { return None };
    f.into_dyn.contains(&self_ty).then(|| method_group(cx, item, inst_sig(cx, i)))
}

#[derive(Default)]
pub struct Facts<'tcx> {
    pub seeds: FxHashSet<(Instance<'tcx>, Local)>,
    /// (a, b): if a needs a pointer, b must give one
    pub edges: Vec<(Node<'tcx>, Node<'tcx>)>,
    /// locals with a value from somewhere the flow can't follow
    pub untracked: FxHashSet<(Instance<'tcx>, Local)>,
    /// parameters some call passes something other than a whole local of this kind
    pub untracked_params: FxHashSet<(Instance<'tcx>, usize)>,
    pub escaping_defs: FxHashSet<DefId>,
    /// the instances made into function pointers, by the pointer's group
    pub reified: FxHashMap<Group<'tcx>, FxHashSet<Instance<'tcx>>>,
    /// the groups closures are made into pointers of: such a pointer is a wrapper giving the closure values (cg.rs
    /// `ClosureFnPointer`), so the closure keeps its form, and the group can't return pointers
    pub closure_groups: FxHashSet<Group<'tcx>>,
    /// group parameters some call passes something other than a whole local of this kind
    pub untracked_gparams: FxHashSet<(Group<'tcx>, usize)>,
    /// fields of local aggregates with a value from somewhere the flow can't follow
    pub untracked_fields: FxHashSet<(Instance<'tcx>, Local, rustc_abi::FieldIdx)>,
    /// whether a function outside std uses an address (`Defs::addrs`)
    pub addrs: bool,
    /// what those addresses point to (`Defs::addressed`)
    pub addressed: FxHashSet<Ty<'tcx>>,
    /// concrete types made into a `dyn`
    pub into_dyn: FxHashSet<Ty<'tcx>>,
    /// functions whose body was compiled (from MIR)
    pub seen: FxHashSet<Instance<'tcx>>,
}
impl<'tcx> Facts<'tcx> {
    pub fn merge(&mut self, o: Facts<'tcx>) {
        self.seeds.extend(o.seeds); self.edges.extend(o.edges); self.untracked.extend(o.untracked); self.untracked_params.extend(o.untracked_params);
        self.addrs |= o.addrs; self.addressed.extend(o.addressed);
        self.escaping_defs.extend(o.escaping_defs); self.into_dyn.extend(o.into_dyn); self.seen.extend(o.seen);
        for (g, is) in o.reified { self.reified.entry(g).or_default().extend(is) }
        self.closure_groups.extend(o.closure_groups);
        self.untracked_gparams.extend(o.untracked_gparams); self.untracked_fields.extend(o.untracked_fields);
    }
}

/// What one function shows
pub fn scan<'tcx>(cx: &Cx<'tcx>, inst: Instance<'tcx>, body: &Body<'tcx>, d: &Defs<'tcx>) {
    let tcx = cx.tcx;
    let mut g = cx.ref_facts.borrow_mut();
    let f = &mut *g;
    f.seen.insert(inst);
    f.addrs |= d.addrs || !d.seeds.is_empty() || !d.raw_fields.is_empty();
    f.addressed.extend(d.addressed.iter().copied());
    for l in &d.seeds { f.seeds.insert((inst, *l)); }
    for (l, ds) in &d.defs {
        let a = Node::Local(inst, *l);
        for x in ds {
            match x {
                Def::Root | Def::Null => {}
                Def::From(m) => f.edges.push((a, Node::Local(inst, *m))),
                Def::Param(i) => f.edges.push((a, Node::Param(inst, *i))),
                Def::Call(Some(c)) => f.edges.push((a, Node::Ret(*c))),
                Def::GCall(g) => f.edges.push((a, Node::GRet(*g))),
                Def::FieldOf(t, k) => f.edges.push((a, Node::Field(inst, *t, *k))),
                Def::Call(None) | Def::Other => { f.untracked.insert((inst, *l)); }
            }
        }
    }
    if refish(cx, body.local_decls[mir::RETURN_PLACE].ty) { f.edges.push((Node::Ret(inst), Node::Local(inst, mir::RETURN_PLACE))) }
    for (c, i, q) in &d.args {
        match q { Arg::Local(q) => f.edges.push((Node::Param(*c, *i), Node::Local(inst, *q))), Arg::Const => {} Arg::Other => { f.untracked_params.insert((*c, *i)); } }
    }
    for ((t, k), ds) in &d.fields {
        let a = Node::Field(inst, *t, *k);
        for x in ds {
            match x { FDef::Local(q) => f.edges.push((a, Node::Local(inst, *q))), FDef::Field(u, j) => f.edges.push((a, Node::Field(inst, *u, *j))), FDef::Root => {} FDef::Other => { f.untracked_fields.insert((inst, *t, *k)); } }
        }
    }
    for (g, i, q) in &d.gargs {
        match q { Arg::Local(q) => f.edges.push((Node::GParam(*g, *i), Node::Local(inst, *q))), Arg::Const => {} Arg::Other => { f.untracked_gparams.insert((*g, *i)); } }
    }
    // functions that escape: turned into fn pointers or closures, or made into a `dyn`
    for bb in body.basic_blocks.iter() {
        for st in &bb.statements {
            let StatementKind::Assign(a) = &st.kind else { continue };
            let Rvalue::Cast(CastKind::PointerCoercion(k, _), o, to) = &a.1 else { continue };
            let from = o.ty(&body.local_decls, tcx);
            match k {
                // a function made into a pointer: a member of the pointer type's group (as cg.rs makes the pointer)
                PointerCoercion::ReifyFnPointer(_) | PointerCoercion::ClosureFnPointer(_) => {
                    let member = match (from.kind(), fn_ptr_group(cx, *to)) {
                        (ty::FnDef(d, a), Some(g)) => Instance::resolve_for_fn_ptr(tcx, cx.env, *d, tcx.instantiate_bound_regions_with_erased(*a)).map(|i| (g, i)),
                        (ty::Closure(_, _), Some(g)) => { f.closure_groups.insert(g); continue }
                        _ => None,
                    };
                    match member { Some((g, i)) => { f.reified.entry(g).or_default().insert(i); } None => if let ty::FnDef(d, _) | ty::Closure(d, _) = from.kind() { f.escaping_defs.insert(*d); } }
                }
                PointerCoercion::Unsize => if is_dyn(cx, *to) { if let Some(c) = pointee(from) { f.into_dyn.insert(c); if let ty::FnDef(d, _) | ty::Closure(d, _) = c.kind() { f.escaping_defs.insert(*d); } } },
                _ => {}
            }
        }
    }
}

fn is_dyn<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool { pointee(t).is_some_and(|p| matches!(cx.tcx.struct_tail_for_codegen(p, cx.env).kind(), ty::Dynamic(..))) }
/// what a pointer, a Box or another smart pointer points at (its first type argument)
fn pointee<'tcx>(mut t: Ty<'tcx>) -> Option<Ty<'tcx>> {
    for _ in 0..4 {
        if let Some(p) = t.builtin_deref(true) { return Some(p) }
        match t.kind() { ty::Adt(_, a) => t = a.types().next()?, _ => return None }
        if !matches!(t.kind(), ty::Adt(..) | ty::Ref(..) | ty::RawPtr(..)) { return Some(t) }
    }
    None
}

/// The backend's own indexing (shims.rs) that gives an element of a JS array for a `usize` index: a place, so it can give
/// that element's pointer too (cg.rs `do_call`)
pub fn place_overlay<'tcx>(cx: &Cx<'tcx>, i: Instance<'tcx>) -> bool {
    match crate::overlay::is_overlay(cx.tcx, i.def_id()) {
        Some("<alloc::vec::Vec as Index>::index" | "<[] as Index>::index" | "[]::get") => i.args.types().nth(1).is_some_and(|t| t.is_usize()),
        Some(_) => iter_ptr_method(cx, i).is_some(),
        None => false,
    }
}
/// The slice iterator's `next`/`next_back` over plain values: the runtime's method that gives the element's pointer
pub fn iter_ptr_method<'tcx>(cx: &Cx<'tcx>, i: Instance<'tcx>) -> Option<&'static str> {
    let m = match crate::overlay::is_overlay(cx.tcx, i.def_id())? {
        "<core::slice::iter::Iter as Iterator>::next" => "nextPtr",
        "<core::slice::iter::Iter as DoubleEndedIterator>::next_back" => "nextBackPtr",
        _ => return None,
    };
    let t = i.args.types().next()?;
    (addr_ref(cx, Ty::new_imm_ref(cx.tcx, cx.tcx.lifetimes.re_erased, t))).then_some(m)
}
/// Whether an instance is called from places nobody can see, or not as a compiled body: its parameters and return
/// keep value form
fn escapes<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>, exported: &FxHashSet<DefId>, i: Instance<'tcx>) -> bool { why_escapes(cx, f, exported, i).is_some() }
fn why_escapes<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>, exported: &FxHashSet<DefId>, i: Instance<'tcx>) -> Option<&'static str> {
    let tcx = cx.tcx;
    let d = i.def_id();
    if !f.seen.contains(&i) { return Some("not compiled") }
    if f.escaping_defs.contains(&d) { return Some("a fn pointer or closure value") }
    if exported.contains(&d) { return Some("exported") }
    if crate::overlay::is_overlay(tcx, d).is_some() { return Some("replaced by the backend") }
    if tcx.codegen_fn_attrs(d).link_section.is_some() || tcx.is_foreign_item(d) { return Some("a JS import") }
    // a trait method of a type made into a `dyn` (conservative: every trait of that type, supertraits included)
    let self_ty = if let Some(imp) = tcx.trait_impl_of_assoc(d) { Some(tcx.impl_trait_ref(imp).instantiate(tcx, i.args).skip_norm_wip().self_ty()) }
        else if tcx.trait_of_assoc(d).is_some() { i.args.types().next() } else { None };
    // (one in a group, `member_group`, shares the group's form instead)
    if self_ty.is_some_and(|s| f.into_dyn.contains(&s)) && member_group(cx, f, i).is_none() { Some("a dyn's method") } else { None }
}

/// The whole program's choice: which locals keep a pointer beside them, and which parameters and return values pass
/// the pointer instead of the value
#[derive(Default, PartialEq, Eq)]
pub struct Plan<'tcx> {
    pub side: FxHashMap<Instance<'tcx>, FxHashSet<Local>>,
    pub params: FxHashSet<(Instance<'tcx>, usize)>,
    pub rets: FxHashSet<Instance<'tcx>>,
    /// group parameters and returns in pointer form: every member's, and every call's through the group
    pub gparams: FxHashSet<(Group<'tcx>, usize)>,
    pub grets: FxHashSet<Group<'tcx>>,
    /// fields of local aggregates that keep a pointer beside the reference they hold
    pub fields: FxHashMap<Instance<'tcx>, FxHashSet<(Local, rustc_abi::FieldIdx)>>,
    /// whether the program uses an address outside std (`Facts::addrs`): arrays that are fields then say where they
    /// sit when a pointer to them is made (cg.rs `arr_field`)
    pub addrs: bool,
    /// the types whose objects record where they sit when a reference to them is made (docs/STORED.md)
    pub addressed: FxHashSet<Ty<'tcx>>,
}
pub fn plan<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>, exported: &FxHashSet<DefId>) -> (Plan<'tcx>, FxHashSet<Node<'tcx>>) {
    let mut next: FxHashMap<Node<'tcx>, Vec<Node<'tcx>>> = FxHashMap::default();
    for (a, b) in &f.edges { next.entry(*a).or_default().push(*b) }
    // a group's members and the group agree both ways: a member's parameter in pointer form puts the group's in it
    // (every call through the group passes a pointer), and the group's puts every member's in it
    let mut members: FxHashMap<Group<'tcx>, FxHashSet<Instance<'tcx>>> = f.reified.clone();
    for i in &f.seen { if let Some(g) = member_group(cx, f, *i) { members.entry(g).or_default().insert(*i); } }
    for (g, ms) in &members {
        for m in ms {
            let s = inst_sig(cx, *m);
            for (k, t) in s.inputs().iter().enumerate() {
                if !refish(cx, *t) { continue }
                next.entry(Node::Param(*m, k)).or_default().push(Node::GParam(*g, k));
                next.entry(Node::GParam(*g, k)).or_default().push(Node::Param(*m, k));
            }
            if refish(cx, s.output()) {
                next.entry(Node::Ret(*m)).or_default().push(Node::GRet(*g));
                next.entry(Node::GRet(*g)).or_default().push(Node::Ret(*m));
            }
        }
    }
    // what the seeds need
    let mut need: FxHashSet<Node<'tcx>> = FxHashSet::default();
    let mut todo: Vec<Node<'tcx>> = f.seeds.iter().map(|(i, l)| Node::Local(*i, *l)).collect();
    while let Some(n) = todo.pop() {
        if !need.insert(n) { continue }
        if let Some(ns) = next.get(&n) { todo.extend(ns.iter().copied()) }
    }
    let wanted = need.clone();
    // and of that, what can have it: every source gives one, every caller passes one, nothing escapes
    loop {
        let bad: Vec<Node<'tcx>> = need.iter().copied().filter(|n| {
            let local_bad = match n { Node::Local(i, l) => f.untracked.contains(&(*i, *l)), Node::Field(i, l, k) => f.untracked_fields.contains(&(*i, *l, *k)), _ => false };
            let side_bad = match n {
                Node::Param(i, k) => escapes(cx, f, exported, *i) || f.untracked_params.contains(&(*i, *k)),
                Node::Ret(i) => !place_overlay(cx, *i) && escapes(cx, f, exported, *i),
                Node::GParam(g, k) => f.untracked_gparams.contains(&(*g, *k)) || !(members.contains_key(g) || f.closure_groups.contains(g)),
                Node::GRet(g) => !members.contains_key(g) || f.closure_groups.contains(g),
                _ => false,
            };
            local_bad || side_bad || next.get(n).is_some_and(|ns| ns.iter().any(|m| !need.contains(m)))
        }).collect();
        if bad.is_empty() { break }
        for n in bad { need.remove(&n); }
    }
    let mut p = Plan { addrs: f.addrs, addressed: if f.addrs { f.addressed.clone() } else { Default::default() }, ..Plan::default() };
    for n in &need {
        match n {
            Node::Local(i, l) => { p.side.entry(*i).or_default().insert(*l); } Node::Param(i, k) => { p.params.insert((*i, *k)); } Node::Ret(i) => { p.rets.insert(*i); }
            Node::GParam(g, k) => { p.gparams.insert((*g, *k)); } Node::GRet(g) => { p.grets.insert(*g); }
            Node::Field(i, l, k) => { p.fields.entry(*i).or_default().insert((*l, *k)); }
        }
    }
    (p, wanted)
}

/// `JS_REF_REPORT=1`: the plan, by function, and what was wanted but can't be had
pub fn report<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>, p: &Plan<'tcx>, wanted: &FxHashSet<Node<'tcx>>, exported: &FxHashSet<DefId>) {
    let name = |i: &Instance<'tcx>| format!("{}", i);
    let mut by: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for n in wanted {
        let (fname, what, ok) = match n {
            Node::Local(i, l) => (name(i), format!("_{}", l.as_usize()), p.side.get(i).is_some_and(|s| s.contains(l))),
            Node::Param(i, k) => (name(i), format!("param {k}"), p.params.contains(&(*i, *k))),
            Node::Ret(i) => (name(i), "return".into(), p.rets.contains(i)),
            Node::GParam(g, k) => (format!("(group {g:?})"), format!("param {k}"), p.gparams.contains(&(*g, *k))),
            Node::GRet(g) => (format!("(group {g:?})"), "return".into(), p.grets.contains(g)),
            Node::Field(i, l, k) => (name(i), format!("_{}.{}", l.as_usize(), k.as_usize()), p.fields.get(i).is_some_and(|s| s.contains(&(*l, *k)))),
        };
        let why = match n { Node::Param(i, k) if !ok => why_escapes(cx, f, exported, *i).or(f.untracked_params.contains(&(*i, *k)).then_some("a caller passes no local")), Node::Ret(i) if !ok && !place_overlay(cx, *i) => why_escapes(cx, f, exported, *i), Node::Local(i, l) if !ok && f.untracked.contains(&(*i, *l)) => Some("from memory or an unknown call"),
            Node::GParam(g, k) if !ok && f.untracked_gparams.contains(&(*g, *k)) => Some("a caller passes no local"),
            Node::GParam(g, k) if !ok => f.reified.get(g).and_then(|ms| ms.iter().find_map(|m| why_escapes(cx, f, exported, *m).or(f.untracked_params.contains(&(*m, *k)).then_some("a direct caller passes no local")).map(|w| (m, w)))).map(|(m, w)| &*Box::leak(format!("member {m}: {w}").into_boxed_str())),
            _ => None };
        by.entry(fname).or_default().push(if ok { what } else { format!("{what} (can't{})", why.map(|w| format!(": {w}")).unwrap_or_default()) });
    }
    let cant = by.values().flatten().filter(|s| s.ends_with("(can't)")).count();
    eprintln!("references to plain values with a pointer: {} of {} functions, {} seeds, {} pointer-form parameters, {} returns, {} can't", by.len(), f.seen.len(), f.seeds.len(), p.params.len(), p.rets.len(), cant);
    for (k, mut v) in by { v.sort(); eprintln!("  {k}: {}", v.join(", ")) }
}
