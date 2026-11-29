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
/// `Option<&T>` of a plain T: null, or the reference's value (its pointer beside: null, or the pointer)
pub fn opt_ref<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool {
    // (null or the value; or, when the value itself may be null, `Option<&Option<u32>>`, a class: cg.rs `ref_value`)
    full() && matches!(t.kind(), ty::Adt(a, args) if cx.tcx.is_lang_item(a.did(), rustc_attr_ir::LangItem::Option) && args.types().next().is_some_and(|x| refval(cx, x))) && matches!(cx.kind(t), Kind::EnumOpt { .. } | Kind::EnumClass)
}
pub fn refish<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool { refval(cx, t) || opt_ref(cx, t) }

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
    /// tuples built once from their elements (`_t = (a, b)`): what each element is. A `rust-call` call (a closure
    /// called through `Fn*`) passes its arguments as one tuple, which the callee receives untupled.
    pub tuples: FxHashMap<Local, Vec<Src>>,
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
    let mut out = Defs { seeds: Default::default(), defs: Default::default(), args: vec![], tuples: Default::default() };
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
    let mut candidates: Vec<(Local, Local)> = vec![];
    // (a body that receives its untupled arguments as one tuple, `spread_arg`: its parameters aren't numbered as its
    // callers' arguments, so they are followed no further)
    for i in 1..=body.arg_count { let l = Local::from_usize(i); if rf(l) { out.defs.entry(l).or_default().push(if body.spread_arg.is_some() { Def::Other } else { Def::Param(i - 1) }) } }
    for bl in body.basic_blocks.iter() {
        for st in &bl.statements {
            let StatementKind::Assign(a) = &st.kind else { continue };
            let (p, r) = &**a;
            // where an address is taken: `r as *const T`, `&raw const *r`
            let made = match r {
                Rvalue::Cast(_, o, to) if to.is_raw_ptr() => whole(o).filter(|q| refval(cx, ty(*q))),
                Rvalue::RawPtr(_, q) if q.projection.len() == 1 && matches!(q.projection[0], ProjectionElem::Deref) && refval(cx, ty(q.local)) => Some(q.local),
                _ => None,
            };
            if let Some(q) = made { if p.projection.is_empty() && full { candidates.push((q, p.local)) } else { out.seeds.insert(q); } }
            if !(p.projection.is_empty() && rf(p.local)) { continue }
            let d = match r {
                Rvalue::Ref(_, _, q) => match q.projection.iter().position(|e| matches!(e, ProjectionElem::Deref)) {
                    _ if full && !consistent_place(q) => Def::Other,
                    None => Def::Root,
                    Some(0) if rf(q.local) => if full && q.projection.len() == 1 { Def::From(q.local) } else { Def::Other },
                    // through a pointer that has an address already (`&mut`, raw, a reference to an object)
                    Some(0) => Def::Root,
                    Some(_) => Def::Other,
                },
                _ if !full => Def::Other,
                Rvalue::Use(o, _) => match o {
                    Operand::Constant(c) if opt_ref(cx, ty(p.local)) && is_null_const(cx, c) => Def::Null,
                    // a constant reference: its place is one cell per constant (cg.rs `const_ptr`)
                    Operand::Constant(_) if refval(cx, ty(p.local)) => Def::Root,
                    Operand::Copy(q) | Operand::Move(q) if q.projection.is_empty() && rf(q.local) => Def::From(q.local),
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
            if let Some(c) = c {
                for (i, (t, a)) in flat_args(cx, body, &out.tuples, func, args).into_iter().enumerate() {
                    if !refish(cx, t) { continue }
                    let src = match a { Src::Const if refval(cx, t) => Arg::Const, Src::Local(q) if rf(q) => Arg::Local(q), _ => Arg::Other };
                    out.args.push((c, i, src));
                }
            }
            if destination.projection.is_empty() && rf(destination.local) { out.defs.entry(destination.local).or_default().push(Def::Call(c)) }
        }
    }
    let ro = read_only(body);
    for (q, ptr) in candidates { if !ro.contains(&ptr) { out.seeds.insert(q); } }
    out
}

/// Raw pointer locals whose address is never used: only read through (`*p`), or cast into other such locals (std's
/// `transmute_copy` reads a value through a cast pointer that way). A reference made into one needs no address: its
/// value can be read through a copy of it.
fn read_only<'tcx>(body: &Body<'tcx>) -> FxHashSet<Local> {
    use mir::visit::{PlaceContext, Visitor};
    // (local, a cast of it into another local)
    struct V { bad: FxHashSet<Local>, casts: Vec<(Local, Local)> }
    impl<'tcx> Visitor<'tcx> for V {
        fn visit_assign(&mut self, p: &mir::Place<'tcx>, r: &Rvalue<'tcx>, l: mir::Location) {
            if let (true, Rvalue::Cast(CastKind::PtrToPtr, Operand::Copy(q) | Operand::Move(q), _)) = (p.projection.is_empty(), r) {
                if q.projection.is_empty() { self.casts.push((q.local, p.local)); return }
            }
            self.super_assign(p, r, l)
        }
        fn visit_place(&mut self, p: &mir::Place<'tcx>, c: PlaceContext, _: mir::Location) {
            let read_through = matches!(p.projection.first(), Some(ProjectionElem::Deref)) && matches!(c, PlaceContext::NonMutatingUse(mir::visit::NonMutatingUseContext::Copy | mir::visit::NonMutatingUseContext::Move | mir::visit::NonMutatingUseContext::Inspect));
            let defined = p.projection.is_empty() && matches!(c, PlaceContext::MutatingUse(mir::visit::MutatingUseContext::Store) | PlaceContext::NonUse(_));
            if !read_through && !defined { self.bad.insert(p.local); }
        }
    }
    let mut v = V { bad: Default::default(), casts: vec![] };
    v.visit_body(body);
    // (the return place leaves the function, though no statement uses it)
    v.bad.insert(mir::RETURN_PLACE);
    // a pointer whose cast is used is used too
    loop {
        let more: Vec<Local> = v.casts.iter().filter(|(a, b)| v.bad.contains(b) && !v.bad.contains(a)).map(|x| x.0).collect();
        if more.is_empty() { break }
        v.bad.extend(more);
    }
    (0..body.local_decls.len()).map(Local::from_usize).filter(|l| !v.bad.contains(l)).collect()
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
pub enum Node<'tcx> { Local(Instance<'tcx>, Local), Param(Instance<'tcx>, usize), Ret(Instance<'tcx>) }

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
    /// concrete types made into a `dyn`
    pub into_dyn: FxHashSet<Ty<'tcx>>,
    /// functions whose body was compiled (from MIR)
    pub seen: FxHashSet<Instance<'tcx>>,
}
impl<'tcx> Facts<'tcx> {
    pub fn merge(&mut self, o: Facts<'tcx>) {
        self.seeds.extend(o.seeds); self.edges.extend(o.edges); self.untracked.extend(o.untracked); self.untracked_params.extend(o.untracked_params);
        self.escaping_defs.extend(o.escaping_defs); self.into_dyn.extend(o.into_dyn); self.seen.extend(o.seen);
    }
}

/// What one function shows
pub fn scan<'tcx>(cx: &Cx<'tcx>, inst: Instance<'tcx>, body: &Body<'tcx>, d: &Defs<'tcx>) {
    let tcx = cx.tcx;
    let mut g = cx.ref_facts.borrow_mut();
    let f = &mut *g;
    f.seen.insert(inst);
    for l in &d.seeds { f.seeds.insert((inst, *l)); }
    for (l, ds) in &d.defs {
        let a = Node::Local(inst, *l);
        for x in ds {
            match x {
                Def::Root | Def::Null => {}
                Def::From(m) => f.edges.push((a, Node::Local(inst, *m))),
                Def::Param(i) => f.edges.push((a, Node::Param(inst, *i))),
                Def::Call(Some(c)) => f.edges.push((a, Node::Ret(*c))),
                Def::Call(None) | Def::Other => { f.untracked.insert((inst, *l)); }
            }
        }
    }
    if refish(cx, body.local_decls[mir::RETURN_PLACE].ty) { f.edges.push((Node::Ret(inst), Node::Local(inst, mir::RETURN_PLACE))) }
    for (c, i, q) in &d.args {
        match q { Arg::Local(q) => f.edges.push((Node::Param(*c, *i), Node::Local(inst, *q))), Arg::Const => {} Arg::Other => { f.untracked_params.insert((*c, *i)); } }
    }
    // functions that escape: turned into fn pointers or closures, or made into a `dyn`
    for bb in body.basic_blocks.iter() {
        for st in &bb.statements {
            let StatementKind::Assign(a) = &st.kind else { continue };
            let Rvalue::Cast(CastKind::PointerCoercion(k, _), o, to) = &a.1 else { continue };
            let from = o.ty(&body.local_decls, tcx);
            match k {
                PointerCoercion::ReifyFnPointer(_) | PointerCoercion::ClosureFnPointer(_) => if let ty::FnDef(d, _) | ty::Closure(d, _) = from.kind() { f.escaping_defs.insert(*d); },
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
    (refval(cx, Ty::new_imm_ref(cx.tcx, cx.tcx.lifetimes.re_erased, t))).then_some(m)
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
    if self_ty.is_some_and(|s| f.into_dyn.contains(&s)) { Some("a dyn's method") } else { None }
}

/// The whole program's choice: which locals keep a pointer beside them, and which parameters and return values pass
/// the pointer instead of the value
#[derive(Default, PartialEq, Eq)]
pub struct Plan<'tcx> {
    pub side: FxHashMap<Instance<'tcx>, FxHashSet<Local>>,
    pub params: FxHashSet<(Instance<'tcx>, usize)>,
    pub rets: FxHashSet<Instance<'tcx>>,
}
pub fn plan<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>, exported: &FxHashSet<DefId>) -> (Plan<'tcx>, FxHashSet<Node<'tcx>>) {
    let mut next: FxHashMap<Node<'tcx>, Vec<Node<'tcx>>> = FxHashMap::default();
    for (a, b) in &f.edges { next.entry(*a).or_default().push(*b) }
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
            let local_bad = match n { Node::Local(i, l) => f.untracked.contains(&(*i, *l)), _ => false };
            let side_bad = match n {
                Node::Param(i, k) => escapes(cx, f, exported, *i) || f.untracked_params.contains(&(*i, *k)),
                Node::Ret(i) => !place_overlay(cx, *i) && escapes(cx, f, exported, *i),
                _ => false,
            };
            local_bad || side_bad || next.get(n).is_some_and(|ns| ns.iter().any(|m| !need.contains(m)))
        }).collect();
        if bad.is_empty() { break }
        for n in bad { need.remove(&n); }
    }
    let mut p = Plan::default();
    for n in &need {
        match n { Node::Local(i, l) => { p.side.entry(*i).or_default().insert(*l); } Node::Param(i, k) => { p.params.insert((*i, *k)); } Node::Ret(i) => { p.rets.insert(*i); } }
    }
    (p, wanted)
}

/// `JS_REF_REPORT=1`: the plan, by function, and what was wanted but can't be had
pub fn report<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>, p: &Plan<'tcx>, wanted: &FxHashSet<Node<'tcx>>, exported: &FxHashSet<DefId>) {
    let name = |i: &Instance<'tcx>| format!("{}", i);
    let mut by: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for n in wanted {
        let (i, what, ok) = match n {
            Node::Local(i, l) => (i, format!("_{}", l.as_usize()), p.side.get(i).is_some_and(|s| s.contains(l))),
            Node::Param(i, k) => (i, format!("param {k}"), p.params.contains(&(*i, *k))),
            Node::Ret(i) => (i, "return".into(), p.rets.contains(i)),
        };
        let why = match n { Node::Param(i, k) if !ok => why_escapes(cx, f, exported, *i).or(f.untracked_params.contains(&(*i, *k)).then_some("a caller passes no local")), Node::Ret(i) if !ok && !place_overlay(cx, *i) => why_escapes(cx, f, exported, *i), Node::Local(i, l) if !ok && f.untracked.contains(&(*i, *l)) => Some("from memory or an unknown call"), _ => None };
        by.entry(name(i)).or_default().push(if ok { what } else { format!("{what} (can't{})", why.map(|w| format!(": {w}")).unwrap_or_default()) });
    }
    let cant = by.values().flatten().filter(|s| s.ends_with("(can't)")).count();
    eprintln!("references to plain values with a pointer: {} of {} functions, {} seeds, {} pointer-form parameters, {} returns, {} can't", by.len(), f.seen.len(), f.seeds.len(), p.params.len(), p.rets.len(), cant);
    for (k, mut v) in by { v.sort(); eprintln!("  {k}: {}", v.join(", ")) }
}
