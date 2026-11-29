//! References to plain values whose address is needed (docs/REFERENCES.md), step 2: the facts and the decision, with
//! no change to the output yet. `JS_REF_REPORT=1` prints the decision.
//!
//! A reference to a plain value (rep.rs `RefVal`) is the value itself in the output. Where the program takes such a
//! reference's address, the reference needs pointer form, and so does everything it was copied from, across calls.
//! Each pass's functions are scanned (`scan`, beside rcfree.rs's): where an address is taken (seeds), how references
//! flow (edges, from what needs pointer form to what must provide it), which locals come from somewhere the flow
//! can't follow (memory, an unknown callee), and which functions are called from places nobody can see (turned into a
//! function pointer, a closure or a `dyn`'s method). `decide` propagates from the seeds.
use crate::cg::Cx;
use crate::rep::Kind;
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_hir::def_id::DefId;
use rustc_middle::mir::{self, Body, CastKind, Local, Operand, ProjectionElem, Rvalue, StatementKind, TerminatorKind};
use rustc_middle::ty::adjustment::PointerCoercion;
use rustc_middle::ty::{self, Instance, InstanceKind, Ty};

/// A place a reference to a plain value can be: a local of a function instance, a parameter, a return value
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Node<'tcx> { Local(Instance<'tcx>, Local), Param(Instance<'tcx>, usize), Ret(Instance<'tcx>) }

#[derive(Default)]
pub struct Facts<'tcx> {
    /// locals whose address is taken
    pub seeds: FxHashSet<(Instance<'tcx>, Local)>,
    /// (a, b): if a needs pointer form, b must provide it
    pub edges: Vec<(Node<'tcx>, Node<'tcx>)>,
    /// locals with a value from somewhere the flow can't follow (loaded from memory, an unknown call's result)
    pub untracked: FxHashSet<(Instance<'tcx>, Local)>,
    /// functions turned into a fn pointer or a closure value
    pub escaping_defs: FxHashSet<DefId>,
    /// concrete types made into a `dyn`: their trait methods are a vtable's, called from places nobody can see
    pub into_dyn: FxHashSet<Ty<'tcx>>,
    pub seen: FxHashSet<Instance<'tcx>>,
}
impl<'tcx> Facts<'tcx> {
    pub fn merge(&mut self, o: Facts<'tcx>) {
        self.seeds.extend(o.seeds); self.edges.extend(o.edges); self.untracked.extend(o.untracked);
        self.escaping_defs.extend(o.escaping_defs); self.into_dyn.extend(o.into_dyn); self.seen.extend(o.seen);
    }
}

fn refval<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool { matches!(cx.kind(t), Kind::RefVal(_)) }
/// a reference that already has pointer form (`&mut`, a reference to an object or a slot): a fine source
fn has_ptr<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool { matches!(t.kind(), ty::Ref(..) | ty::RawPtr(..)) && !refval(cx, t) }

/// What one function shows
pub fn scan<'tcx>(cx: &Cx<'tcx>, inst: Instance<'tcx>, body: &Body<'tcx>) {
    let tcx = cx.tcx;
    let mut g = cx.ref_facts.borrow_mut();
    let f = &mut *g;
    f.seen.insert(inst);
    let ty = |l: Local| body.local_decls[l].ty;
    let rv = |l: Local| refval(cx, ty(l));
    // parameters and the return value
    for i in 1..=body.arg_count { let l = Local::from_usize(i); if rv(l) { f.edges.push((Node::Local(inst, l), Node::Param(inst, i - 1))) } }
    if rv(mir::RETURN_PLACE) { f.edges.push((Node::Ret(inst), Node::Local(inst, mir::RETURN_PLACE))) }
    let local_of = |o: &Operand<'tcx>| match o { Operand::Copy(p) | Operand::Move(p) if p.projection.is_empty() => Some(p.local), _ => None };
    for bb in body.basic_blocks.iter() {
        for st in &bb.statements {
            let StatementKind::Assign(a) = &st.kind else { continue };
            let (p, r) = &**a;
            // where an address is taken: `r as *const T`, `&raw const *r` (and of a field of what r is kept as)
            match r {
                Rvalue::Cast(_, o, to) if to.is_raw_ptr() => if let Some(q) = local_of(o) { if rv(q) { f.seeds.insert((inst, q)); } },
                Rvalue::RawPtr(_, q) if matches!(q.projection.first(), Some(ProjectionElem::Deref)) && rv(q.local) => { f.seeds.insert((inst, q.local)); }
                _ => {}
            }
            // functions that escape: turned into fn pointers or closures, or made into a `dyn`
            if let Rvalue::Cast(CastKind::PointerCoercion(k, _), o, to) = r {
                let from = o.ty(&body.local_decls, tcx);
                match k {
                    PointerCoercion::ReifyFnPointer(_) | PointerCoercion::ClosureFnPointer(_) => if let ty::FnDef(d, _) | ty::Closure(d, _) = from.kind() { f.escaping_defs.insert(*d); },
                    PointerCoercion::Unsize => if is_dyn(cx, *to) { if let Some(c) = pointee(cx, from) { f.into_dyn.insert(c); if let ty::FnDef(d, _) | ty::Closure(d, _) = c.kind() { f.escaping_defs.insert(*d); } } },
                    _ => {}
                }
            }
            // how a reference to a plain value gets its value
            if !(p.projection.is_empty() && rv(p.local)) { continue }
            let a = Node::Local(inst, p.local);
            match r {
                Rvalue::Use(o, _) | Rvalue::Cast(_, o, _) => match local_of(o) {
                    Some(q) if rv(q) => f.edges.push((a, Node::Local(inst, q))),
                    Some(q) if has_ptr(cx, ty(q)) => {}
                    _ => { f.untracked.insert((inst, p.local)); }
                },
                Rvalue::Ref(_, _, src) => match src.projection.iter().position(|e| matches!(e, ProjectionElem::Deref)) {
                    // `&x`, `&v[i]`, `&s.field`: a place, which can always give a pointer
                    None => {}
                    // `&*q` or `&(*q).field` of another reference: q's form decides
                    Some(0) => if rv(src.local) { if src.projection.len() == 1 { f.edges.push((a, Node::Local(inst, src.local))) } else { f.untracked.insert((inst, p.local)); } },
                    // through a reference loaded from memory (`&**pp`)
                    Some(_) => { f.untracked.insert((inst, p.local)); }
                },
                _ => { f.untracked.insert((inst, p.local)); }
            }
        }
        // calls: arguments to the callee's parameters, its return to the result
        let t = bb.terminator();
        if let TerminatorKind::Call { func, args, destination, .. } = &t.kind {
            let callee = match func.ty(&body.local_decls, tcx).kind() {
                ty::FnDef(d, a) => Instance::try_resolve(tcx, cx.env, *d, tcx.instantiate_bound_regions_with_erased(*a)).ok().flatten().filter(|i| matches!(i.def, InstanceKind::Item(_))),
                _ => None,
            };
            let dest_rv = destination.projection.is_empty() && rv(destination.local);
            match callee {
                Some(c) => {
                    for (i, a) in args.iter().enumerate() { if let Some(q) = local_of(&a.node) { if rv(q) { f.edges.push((Node::Param(c, i), Node::Local(inst, q))) } } }
                    if dest_rv { f.edges.push((Node::Local(inst, destination.local), Node::Ret(c))) }
                }
                // a call through a fn pointer or a vtable, an intrinsic or a shim: its result comes from nowhere known
                None => if dest_rv { f.untracked.insert((inst, destination.local)); },
            }
        }
    }
}

fn is_dyn<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> bool { pointee(cx, t).is_some_and(|p| matches!(cx.tcx.struct_tail_for_codegen(p, cx.env).kind(), ty::Dynamic(..))) }
/// what a pointer, a Box or another smart pointer points at (its first type argument)
fn pointee<'tcx>(_cx: &Cx<'tcx>, mut t: Ty<'tcx>) -> Option<Ty<'tcx>> {
    for _ in 0..4 {
        if let Some(p) = t.builtin_deref(true) { return Some(p) }
        match t.kind() { ty::Adt(_, a) => t = a.types().next()?, _ => return None }
        if !matches!(t.kind(), ty::Adt(..) | ty::Ref(..) | ty::RawPtr(..)) { return Some(t) }
    }
    None
}

/// Whether an instance is called from places nobody can see: so its parameters and return keep value form
fn escapes<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>, i: Instance<'tcx>) -> bool {
    let tcx = cx.tcx;
    let d = i.def_id();
    if f.escaping_defs.contains(&d) { return true }
    // a trait method for a type made into a `dyn` (conservative: every trait of that type, supertraits included)
    let self_ty = if let Some(imp) = tcx.trait_impl_of_assoc(d) { Some(tcx.impl_trait_ref(imp).instantiate(tcx, i.args).skip_norm_wip().self_ty()) }
        else if tcx.trait_of_assoc(d).is_some() { i.args.types().next() } else { None };
    self_ty.is_some_and(|s| f.into_dyn.iter().any(|c| *c == s))
}

/// The decision: what needs pointer form, and what of it can't have it
pub struct Decision<'tcx> { pub needed: FxHashSet<Node<'tcx>>, pub cannot: Vec<(Node<'tcx>, &'static str)> }
pub fn decide<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>) -> Decision<'tcx> {
    let mut next: FxHashMap<Node<'tcx>, Vec<Node<'tcx>>> = FxHashMap::default();
    for (a, b) in &f.edges { next.entry(*a).or_default().push(*b) }
    let mut needed: FxHashSet<Node<'tcx>> = FxHashSet::default();
    let mut todo: Vec<Node<'tcx>> = f.seeds.iter().map(|(i, l)| Node::Local(*i, *l)).collect();
    while let Some(n) = todo.pop() {
        if !needed.insert(n) { continue }
        if let Some(ns) = next.get(&n) { todo.extend(ns.iter().copied()) }
    }
    let mut cannot = vec![];
    for n in &needed {
        match n {
            Node::Local(i, l) if f.untracked.contains(&(*i, *l)) => cannot.push((*n, "from memory or an unknown call")),
            Node::Param(i, _) | Node::Ret(i) if escapes(cx, f, *i) => cannot.push((*n, "called through a fn pointer or a vtable")),
            _ => {}
        }
    }
    Decision { needed, cannot }
}

/// `JS_REF_REPORT=1`: the decision, by function
pub fn report<'tcx>(cx: &Cx<'tcx>, f: &Facts<'tcx>, d: &Decision<'tcx>) {
    let tcx = cx.tcx;
    let name = |i: &Instance<'tcx>| crate::overlay::path(tcx, i.def_id());
    let mut by: FxHashMap<String, Vec<String>> = FxHashMap::default();
    for n in &d.needed {
        let (i, what) = match n { Node::Local(i, l) => (i, format!("_{}", l.as_usize())), Node::Param(i, k) => (i, format!("param {k}")), Node::Ret(i) => (i, "return".into()) };
        let why = d.cannot.iter().find(|c| c.0 == *n).map(|c| format!(" (can't: {})", c.1)).unwrap_or_default();
        by.entry(name(i)).or_default().push(format!("{what}{why}"));
    }
    let mut keys: Vec<&String> = by.keys().collect();
    keys.sort();
    eprintln!("references to plain values in pointer form: {} of {} functions, {} seeds, {} can't", by.len(), f.seen.len(), f.seeds.len(), d.cannot.len());
    for k in keys { let mut v = by[k].clone(); v.sort(); eprintln!("  {k}: {}", v.join(", ")) }
}
