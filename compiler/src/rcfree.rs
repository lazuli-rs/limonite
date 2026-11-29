//! `Rc<T>` without reference counting, for each `T` whose counts no code can observe.
//!
//! JS's garbage collector frees memory, so an `Rc`'s strong and weak counts matter only where something can see them:
//! code that reads them (`get_mut`, `try_unwrap`, `strong_count`, `Weak::upgrade`, ...), or dropping the value when
//! the last `Rc` goes, if that drop does something a program can see. For every other `T` (its "payload"), the patched
//! std (patch-std.py) skips the increments (`limonite_counted::<T>()` is false, shims.rs), and `Rc<T>`'s and `Weak<T>`'s
//! drops do nothing (`drop_matters`, cg.rs): the counts stay at 1, `T`'s drop never runs, and the GC frees it.
//!
//! Which `T`s these are depends on every function in the output, so `module::compile` works in passes: a first pass
//! lowers every reachable function with all counts kept, only to collect what this file looks for (`scan`); the
//! choice is made from that (`eligible`); the real pass uses it and is scanned too, and the choice is checked again
//! against everything both passes saw. Anything the check removes means one more pass. The output is therefore
//! always one whose own code was checked against the choice it was made with.
//!
//! Counts are kept for a payload `T` when any of these holds (each is judged on monomorphized code, with the
//! functions rustc's MIR inliner put inside others found through their source scopes):
//! - an `alloc::rcs::rc` function that is not in `PLAIN`/`RAW_*` below is used with it (the count readers, UniqueRc,
//!   anything new): unknown means observable;
//! - an allocator other than `Global`;
//! - dropping `T` is observable: a `Drop` impl anywhere in its drop glue, an `Rc`/`Weak` of a payload that keeps its
//!   counts, or a `dyn` value some concrete type with an observable drop was made into;
//! - it shares an allocation with a payload that keeps them. Allocations change payload type by unsizing
//!   (`Rc<C>` to `Rc<dyn Fn()>`, `Rc<[T; N]>` to `Rc<[T]>`), by pointer casts and transmutes between Rc-ish types,
//!   by a union holding two, and by `into_raw`/`as_ptr` followed by `from_raw`/`increment_strong_count` (tied by
//!   layout, as `from_raw`'s contract allows).
//!
//! Not tracked: an Rc allocation's pointer turned into an integer or a byte pointer and later back into an `Rc` of
//! another type without going through `from_raw` (beyond `from_raw`'s contract). `JS_KEEP_RC_COUNTS=1` turns all
//! of this off.
use crate::cg::Cx;
use crate::overlay;
use rustc_data_structures::fx::{FxHashMap, FxHashSet};
use rustc_hir::def::DefKind;
use rustc_hir::def_id::DefId;
use rustc_middle::mir::{self, Body, CastKind, Rvalue, StatementKind, TerminatorKind};
use rustc_middle::ty::adjustment::PointerCoercion;
use rustc_middle::ty::{self, Instance, InstanceKind, Ty, TyCtxt};

/// `alloc::rcs::rc` functions that neither read a count nor change one except through the patched places (Rc::clone,
/// Rc::drop, Rc::downgrade, Weak::clone, Weak::drop), and change an allocation's payload type only between the
/// payloads in their signature (which are tied)
const PLAIN: &[&str] = &[
    "fn rc_inner_layout_for_value_layout", "fn data_offset", "fn data_offset_alignment", "fn is_dangling", "fn limonite_counted",
    // construction (a new allocation, counts at 1)
    "Rc::new", "Rc::new_in", "Rc::try_new", "Rc::try_new_in", "Rc::pin", "Rc::pin_in", "Rc::new_cyclic", "Rc::new_cyclic_in",
    "Rc::new_uninit", "Rc::new_uninit_in", "Rc::new_zeroed", "Rc::new_zeroed_in", "Rc::try_new_uninit", "Rc::try_new_uninit_in",
    "Rc::try_new_zeroed", "Rc::try_new_zeroed_in", "Rc::new_uninit_slice", "Rc::new_uninit_slice_in", "Rc::new_zeroed_slice",
    "Rc::new_zeroed_slice_in", "Rc::allocate_for_layout", "Rc::try_allocate_for_layout", "Rc::allocate_for_ptr_in",
    "Rc::allocate_for_slice", "Rc::allocate_for_slice_in", "Rc::copy_from_slice", "Rc::from_iter_exact", "Rc::from_box_in",
    "Rc::clone_from_ref", "Rc::clone_from_ref_in", "Rc::try_clone_from_ref", "Rc::try_clone_from_ref_in",
    "<Rc as RcFromSlice>::from_slice", "<Rc as Default>::default", "<Pin as Default>::default", "<Rc as From>::from",
    "<Rc as FromIterator>::from_iter", "<_ as ToRcSlice>::to_rc_slice",
    // a payload type change, from one payload in the signature to another (the raw pointers inside are std's own)
    "Rc::assume_init", "Rc::into_array", "<Rc as TryFrom>::try_from", "Rc::downcast", "Rc::downcast_unchecked",
    // the pointer and the value
    "Rc::inner", "Rc::from_inner", "Rc::from_inner_in", "Rc::from_ptr", "Rc::from_ptr_in", "Rc::into_inner_with_allocator",
    "Rc::allocator", "Rc::ptr_eq", "Rc::get_mut_unchecked", "<Rc as Deref>::deref", "<Rc as Borrow>::borrow", "<Rc as AsRef>::as_ref",
    "<Rc as RcEqIdent>::eq", "<Rc as RcEqIdent>::ne", "<Rc as PartialEq>::eq", "<Rc as PartialEq>::ne", "<Rc as PartialOrd>::partial_cmp",
    "<Rc as PartialOrd>::lt", "<Rc as PartialOrd>::le", "<Rc as PartialOrd>::gt", "<Rc as PartialOrd>::ge", "<Rc as Ord>::cmp",
    "<Rc as Hash>::hash", "<Rc as Display>::fmt", "<Rc as Debug>::fmt", "<Rc as Pointer>::fmt",
    "Weak::new", "Weak::new_in", "Weak::inner", "Weak::allocator", "Weak::ptr_eq", "<Weak as Debug>::fmt", "<Weak as Default>::default",
    // the patched ones; drop_slow runs only from Rc::drop
    "<Rc as Clone>::clone", "<Rc as Drop>::drop", "Rc::drop_slow", "Rc::downgrade", "<Weak as Clone>::clone", "<Weak as Drop>::drop",
];
/// where a raw pointer to an allocation comes from, and where it goes back into an Rc or a Weak
const RAW_SOURCE: &[&str] = &["Rc::into_raw", "Rc::into_raw_with_allocator", "Weak::into_raw", "Weak::into_raw_with_allocator"];
/// (not a source in `from_raw`'s contract, but used that way; only an exactly matching layout is tied)
const RAW_SOURCE_PTR: &[&str] = &["Rc::as_ptr", "Weak::as_ptr"];
const RAW_TARGET: &[&str] = &["Rc::from_raw", "Rc::from_raw_in", "Rc::increment_strong_count", "Rc::increment_strong_count_in",
    "Rc::decrement_strong_count", "Rc::decrement_strong_count_in", "Weak::from_raw", "Weak::from_raw_in"];

#[derive(Default)]
pub struct Facts<'tcx> {
    /// why nothing is skipped at all (the switch, or a std without the patch)
    pub off: Option<String>,
    /// every payload seen
    pub seen: FxHashSet<Ty<'tcx>>,
    /// payloads whose counts something may read
    pub observed: FxHashSet<Ty<'tcx>>,
    /// payloads that may share an allocation
    pub ties: Vec<(Ty<'tcx>, Ty<'tcx>)>,
    /// (payload, only from `as_ptr`)
    pub raw_sources: FxHashMap<Ty<'tcx>, bool>,
    pub raw_targets: FxHashSet<Ty<'tcx>>,
    /// the concrete types made into each `dyn` type, by any pointer
    pub dyn_members: FxHashMap<Ty<'tcx>, FxHashSet<Ty<'tcx>>>,
    /// `dyn A` to `dyn B`
    pub upcasts: FxHashSet<(Ty<'tcx>, Ty<'tcx>)>,
    /// vtables in constants: the concrete type and the trait
    pub const_vtables: FxHashSet<(Ty<'tcx>, Option<DefId>)>,
    /// for each function or inlined body met: why (for JS_RC_REPORT)
    pub why: FxHashMap<Ty<'tcx>, String>,
    /// some function has a `&mut`/`*mut` to a TypeId held in place, so TypeIds may be written in place and can't be
    /// shared (cg.rs `type_id_writes`)
    pub type_id_written: bool,
    /// references to plain values whose address is needed (refaddr.rs)
    pub refs: crate::refaddr::Facts<'tcx>,
    /// DefId -> in alloc::rcs::rc; ADT DefId -> 1 Rc/Weak/UniqueRc(Uninit), 2 RcInner, 3 Global, 0 other
    in_rc: FxHashMap<DefId, bool>,
    adt: FxHashMap<DefId, u8>,
}

impl<'tcx> Facts<'tcx> {
    pub fn merge(&mut self, o: Facts<'tcx>) {
        if self.off.is_none() { self.off = o.off }
        self.type_id_written |= o.type_id_written;
        self.refs.merge(o.refs);
        self.seen.extend(o.seen); self.observed.extend(o.observed); self.ties.extend(o.ties);
        for (t, p) in o.raw_sources { let e = self.raw_sources.entry(t).or_insert(p); *e &= p }
        self.raw_targets.extend(o.raw_targets);
        for (d, m) in o.dyn_members { self.dyn_members.entry(d).or_default().extend(m) }
        self.upcasts.extend(o.upcasts); self.const_vtables.extend(o.const_vtables);
        for (t, w) in o.why { self.why.entry(t).or_insert(w); }
    }
    fn in_rc(&mut self, tcx: TyCtxt<'tcx>, d: DefId) -> bool {
        *self.in_rc.entry(d).or_insert_with(|| {
            if tcx.crate_name(d.krate).as_str() != "alloc" { return false }
            let p = tcx.def_path(d);
            let n: Vec<String> = p.data.iter().take(2).map(|x| x.data.get_opt_name().map(|s| s.to_string()).unwrap_or_default()).collect();
            n == ["rcs", "rc"]
        })
    }
    fn adt(&mut self, tcx: TyCtxt<'tcx>, d: DefId) -> u8 {
        *self.adt.entry(d).or_insert_with(|| match overlay::path(tcx, d).as_str() {
            "alloc::rcs::rc::Rc" | "alloc::rcs::rc::Weak" | "alloc::rcs::rc::UniqueRc" | "alloc::rcs::rc::UniqueRcUninit" => 1,
            "alloc::rcs::rc::RcInner" => 2,
            "alloc::alloc::Global" => 3,
            _ => 0,
        })
    }
    fn observe(&mut self, t: Ty<'tcx>, why: &str) { self.seen.insert(t); if self.observed.insert(t) { self.why.entry(t).or_insert_with(|| why.to_string()); } }
    /// the payloads a type holds directly (not inside a payload); a non-Global allocator makes its payload observed
    fn payloads(&mut self, tcx: TyCtxt<'tcx>, t: Ty<'tcx>, out: &mut Vec<Ty<'tcx>>, depth: u32) { self.walk(tcx, t, out, depth, false) }
    /// `shallow`: only through what can be this allocation's own pointer (a reference, Option, Result, Pin, NonNull, a
    /// tuple), not into values (`Rc::new((Rc<A>, Rc<B>))` holds other allocations)
    fn walk(&mut self, tcx: TyCtxt<'tcx>, t: Ty<'tcx>, out: &mut Vec<Ty<'tcx>>, depth: u32, shallow: bool) {
        if depth > 8 { return }
        match t.kind() {
            ty::Adt(a, args) => match self.adt(tcx, a.did()) {
                1 => {
                    let x = args.type_at(0);
                    // (`drop_slow` makes a `Weak<T, &A>`)
                    if let Some(al) = args.types().nth(1) { if !matches!(al.peel_refs().kind(), ty::Adt(g, _) if self.adt(tcx, g.did()) == 3) { self.observe(x, &format!("allocator {al}")) } }
                    self.seen.insert(x); out.push(x);
                }
                2 => { let x = args.type_at(0); self.seen.insert(x); out.push(x) }
                _ if shallow && !matches!(tcx.item_name(a.did()).as_str(), "Option" | "Result" | "Pin" | "NonNull" | "ManuallyDrop") => {}
                _ => for x in args.types() { self.walk(tcx, x, out, depth + 1, shallow) },
            },
            ty::Slice(_) | ty::Array(..) if shallow => {}
            ty::Ref(_, i, _) | ty::RawPtr(i, _) | ty::Slice(i) | ty::Array(i, _) | ty::Pat(i, _) => self.walk(tcx, *i, out, depth + 1, shallow),
            ty::Tuple(ts) => for x in ts.iter() { self.walk(tcx, x, out, depth + 1, shallow) },
            _ => {}
        }
    }
    fn tie_all(&mut self, ts: &[Ty<'tcx>]) { for w in ts.windows(2) { if w[0] != w[1] { self.ties.push((w[0], w[1])) } } }
}

fn norm<'tcx>(cx: &Cx<'tcx>, t: Ty<'tcx>) -> Ty<'tcx> { cx.tcx.normalize_erasing_regions(cx.env, ty::Unnormalized::new_wip(cx.tcx.erase_and_anonymize_regions(t))) }

/// `Rc::new`, `<Rc as Clone>::clone`, `<_ as ToRcSlice>::to_rc_slice`, `fn limonite_counted`
fn api_name(tcx: TyCtxt<'_>, d: DefId) -> String {
    let name = tcx.opt_item_name(d).map(|s| s.to_string()).unwrap_or_default();
    let Some(parent) = tcx.opt_parent(d) else { return format!("? {name}") };
    let adt = |t: Ty<'_>| match t.kind() { ty::Adt(a, _) => tcx.item_name(a.did()).to_string(), _ => "_".into() };
    match tcx.def_kind(parent) {
        DefKind::Impl { of_trait: true } => {
            let s = adt(tcx.type_of(parent).instantiate_identity().skip_norm_wip());
            let tr = tcx.impl_trait_ref(parent).instantiate_identity().skip_norm_wip();
            format!("<{s} as {}>::{name}", tcx.item_name(tr.def_id))
        }
        DefKind::Impl { of_trait: false } => format!("{}::{name}", adt(tcx.type_of(parent).instantiate_identity().skip_norm_wip())),
        DefKind::Trait => format!("<_ as {}>::{name}", tcx.item_name(parent)),
        DefKind::Mod => format!("fn {name}"),
        _ => format!("nested {name}"),
    }
}

/// One `alloc::rcs::rc` function present in the output (a function of its own, inlined into one, or a call to an
/// overlay). `internal`: called from another one (std's own raw pointers, which the outer one accounts for).
fn occurrence<'tcx>(cx: &Cx<'tcx>, f: &mut Facts<'tcx>, i: Instance<'tcx>, internal: bool) {
    let tcx = cx.tcx;
    let d = i.def_id();
    // (a closure in one of them comes with its function)
    if !f.in_rc(tcx, d) || tcx.is_closure_like(d) || !matches!(tcx.def_kind(d), DefKind::Fn | DefKind::AssocFn) { return }
    let name = api_name(tcx, d);
    // the count primitives: judged by the function they are in
    if name.contains("RcInnerPtr") { return }
    let mut ps: Vec<Ty<'tcx>> = vec![];
    if let Some(parent) = tcx.opt_parent(d) {
        let st = match tcx.def_kind(parent) {
            DefKind::Impl { .. } => Some(tcx.type_of(parent).instantiate(tcx, i.args).skip_norm_wip()),
            DefKind::Trait => i.args.types().next(),
            _ => None,
        };
        if let Some(st) = st { f.payloads(tcx, norm(cx, st), &mut ps, 0) }
    }
    // the function's own type arguments (a downcast's target, `map`'s result), without allocators
    let own: Vec<Ty<'tcx>> = i.args.types().map(|t| norm(cx, t)).filter(|t| !matches!(t.kind(), ty::Adt(a, _) if f.adt(tcx, a.did()) == 3)).collect();
    let is = |l: &[&str]| l.contains(&name.as_str());
    if is(PLAIN) {
        // every payload in the signature: one allocation
        let sig = tcx.instantiate_bound_regions_with_erased(tcx.fn_sig(d).instantiate(tcx, i.args).skip_norm_wip());
        let mut all = ps.clone();
        for t in sig.inputs().iter().chain([&sig.output()]) { f.walk(tcx, norm(cx, *t), &mut all, 0, true) }
        all.sort_by_key(|t| format!("{t:?}")); all.dedup();
        f.tie_all(&all);
    } else if (is(RAW_SOURCE) || is(RAW_SOURCE_PTR) || is(RAW_TARGET)) && internal {
    } else if is(RAW_SOURCE) || is(RAW_SOURCE_PTR) {
        let ptr = is(RAW_SOURCE_PTR);
        for t in &ps { let e = f.raw_sources.entry(*t).or_insert(ptr); *e &= ptr }
    } else if is(RAW_TARGET) {
        f.raw_targets.extend(ps.iter().copied());
    } else {
        let why = format!("uses {name}");
        for t in ps.iter().chain(&own) { f.observe(*t, &why) }
        for t in own { let mut more = vec![]; f.payloads(tcx, t, &mut more, 0); for x in more { f.observe(x, &why) } }
    }
}

/// the dyn type and what is made into it, for an unsizing cast (`Rc<C>` to `Rc<dyn Fn()>`, `&C` to `&dyn T`, `Box<dyn
/// A>` to `Box<dyn B>`)
fn unsize_pair<'tcx>(cx: &Cx<'tcx>, from: Ty<'tcx>, to: Ty<'tcx>, depth: u32) -> Option<(Ty<'tcx>, Ty<'tcx>)> {
    if depth > 8 { return None }
    if let (ty::Pat(a, _), ty::Pat(b, _)) = (from.kind(), to.kind()) { return unsize_pair(cx, *a, *b, depth + 1) }
    if let (Some(mut x), Some(mut y)) = (from.builtin_deref(true), to.builtin_deref(true)) {
        // a struct with an unsized tail (RcInner<C> to RcInner<dyn T>)
        while let (ty::Adt(a, ga), ty::Adt(b, gb)) = (x.kind(), y.kind()) {
            if a != b || !a.is_struct() { break }
            let Some(l) = a.non_enum_variant().fields.iter().last() else { break };
            x = norm(cx, cx.field_ty(l, *ga)); y = norm(cx, cx.field_ty(l, *gb));
        }
        return Some((x, y));
    }
    if let (ty::Adt(a, ga), ty::Adt(b, gb)) = (from.kind(), to.kind()) {
        if a == b && a.is_struct() {
            for fd in a.non_enum_variant().fields.iter() {
                let (x, y) = (norm(cx, cx.field_ty(fd, *ga)), norm(cx, cx.field_ty(fd, *gb)));
                if x != y { return unsize_pair(cx, x, y, depth + 1) }
            }
        }
    }
    None
}

fn cast<'tcx>(cx: &Cx<'tcx>, f: &mut Facts<'tcx>, unsize: bool, from: Ty<'tcx>, to: Ty<'tcx>) {
    let tcx = cx.tcx;
    if from == to { return }
    let (mut a, mut b) = (vec![], vec![]);
    f.payloads(tcx, from, &mut a, 0);
    f.payloads(tcx, to, &mut b, 0);
    // one allocation seen as another payload type (a cast from a byte pointer is a new allocation's)
    if !a.is_empty() && !b.is_empty() { a.extend(b); a.sort_by_key(|t| format!("{t:?}")); a.dedup(); f.tie_all(&a) }
    // what a dyn value can be: made from a concrete type by unsizing; from another dyn type by an upcast, a pointer
    // cast or a transmute
    if let Some((x, y)) = unsize_pair(cx, from, to, 0) {
        match (x.kind(), y.kind()) {
            (ty::Dynamic(..), ty::Dynamic(..)) => { if x != y { f.upcasts.insert((x, y)); } }
            (_, ty::Dynamic(..)) if unsize => { f.dyn_members.entry(y).or_default().insert(x); }
            _ => {}
        }
    }
}

/// What one function's monomorphized MIR shows (module.rs: every function, in every pass)
pub fn scan<'tcx>(cx: &Cx<'tcx>, inst: Instance<'tcx>, body: &Body<'tcx>) {
    if cx.rc_facts.borrow().off.is_some() { return }
    let tcx = cx.tcx;
    let mut f = cx.rc_facts.borrow_mut();
    let f = &mut *f;
    occurrence(cx, f, inst, false);
    // inside another alloc::rcs::rc function, from this scope out
    let inside = |f: &mut Facts<'tcx>, mut s: Option<mir::SourceScope>| {
        while let Some(x) = s { let sd = &body.source_scopes[x]; if let Some((i, _)) = sd.inlined { if f.in_rc(tcx, i.def_id()) { return true } } s = sd.parent_scope }
        f.in_rc(tcx, inst.def_id())
    };
    // what rustc's MIR inliner put into it
    for sc in body.source_scopes.iter() { if let Some((i, _)) = sc.inlined { let n = inside(f, sc.parent_scope); occurrence(cx, f, i, n) } }
    for bb in body.basic_blocks.iter() {
        for st in &bb.statements {
            if let StatementKind::Assign(b) = &st.kind {
                if let Rvalue::Cast(k, op, to) = &b.1 {
                    let from = op.ty(&body.local_decls, tcx);
                    if matches!(k, CastKind::IntToInt | CastKind::FloatToInt | CastKind::FloatToFloat | CastKind::IntToFloat | CastKind::FnPtrToPtr) { continue }
                    cast(cx, f, matches!(k, CastKind::PointerCoercion(PointerCoercion::Unsize, _)), norm(cx, from), norm(cx, *to));
                }
            }
        }
        let t = bb.terminator();
        if let TerminatorKind::Call { func, args, .. } = &t.kind {
            if let ty::FnDef(d, a) = func.ty(&body.local_decls, tcx).kind() {
                if let Ok(Some(i)) = Instance::try_resolve(tcx, cx.env, *d, tcx.instantiate_bound_regions_with_erased(*a)) {
                    if let InstanceKind::Intrinsic(id) = i.def {
                        if matches!(tcx.item_name(id).as_str(), "transmute" | "transmute_unchecked") && args.len() == 1 {
                            let ts: Vec<Ty<'tcx>> = i.args.types().collect();
                            if ts.len() == 2 { cast(cx, f, false, norm(cx, ts[0]), norm(cx, ts[1])) }
                        }
                    } else { let n = inside(f, Some(t.source_info.scope)); occurrence(cx, f, i, n) }
                }
            }
        }
    }
    // a union with two payloads in its fields reads one as the other
    for l in body.local_decls.iter() {
        if let ty::Adt(a, args) = l.ty.kind() {
            if a.is_union() {
                let mut ps = vec![];
                for fd in a.non_enum_variant().fields.iter() { f.payloads(tcx, norm(cx, cx.field_ty(fd, *args)), &mut ps, 0) }
                ps.sort_by_key(|t| format!("{t:?}")); ps.dedup();
                if ps.len() > 1 { f.tie_all(&ps) }
            }
        }
    }
}

/// What a `dyn` value may hold, for the drops (cg.rs `dm`): concrete types made into it, also through upcasts, and
/// constants' vtables for the same trait. A dyn type nothing is made into has no values, so none is dropped.
pub struct DynInfo<'tcx> { pub members: FxHashMap<Ty<'tcx>, FxHashSet<Ty<'tcx>>>, pub consts: FxHashMap<Option<DefId>, Vec<Ty<'tcx>>> }
impl<'tcx> DynInfo<'tcx> {
    pub fn of(&self, d: Ty<'tcx>) -> Option<Vec<Ty<'tcx>>> {
        let mut out: Vec<Ty<'tcx>> = self.members.get(&d).map(|m| m.iter().copied().collect()).unwrap_or_default();
        if let ty::Dynamic(p, ..) = d.kind() { if let Some(c) = self.consts.get(&p.principal_def_id()) { out.extend(c.iter().copied()) } }
        Some(out)
    }
}

struct Uf<'tcx>(FxHashMap<Ty<'tcx>, Ty<'tcx>>);
impl<'tcx> Uf<'tcx> {
    fn root(&mut self, t: Ty<'tcx>) -> Ty<'tcx> {
        let p = *self.0.entry(t).or_insert(t);
        if p == t { return t }
        let r = self.root(p); self.0.insert(t, r); r
    }
    fn union(&mut self, a: Ty<'tcx>, b: Ty<'tcx>) { let (x, y) = (self.root(a), self.root(b)); if x != y { self.0.insert(x, y); } }
}

/// The payloads whose counts can be skipped, from everything seen so far. With `start` (the choice an output was made
/// with), a subset of it: equal when that output is right.
pub fn eligible<'tcx>(tcx: TyCtxt<'tcx>, f: &Facts<'tcx>, start: Option<&FxHashSet<Ty<'tcx>>>) -> FxHashSet<Ty<'tcx>> { choose(tcx, f, start).0 }
/// and why each other payload keeps its counts
fn choose<'tcx>(tcx: TyCtxt<'tcx>, f: &Facts<'tcx>, start: Option<&FxHashSet<Ty<'tcx>>>) -> (FxHashSet<Ty<'tcx>>, FxHashMap<Ty<'tcx>, String>) {
    if f.off.is_some() { return Default::default() }
    let cx = Cx::new(tcx);
    let mut uf = Uf(FxHashMap::default());
    let all: Vec<Ty<'tcx>> = f.seen.iter().copied().chain(f.ties.iter().flat_map(|x| [x.0, x.1])).chain(f.raw_targets.iter().copied()).chain(f.raw_sources.keys().copied()).collect();
    for t in &all { uf.root(*t); }
    for (a, b) in &f.ties { uf.union(*a, *b) }
    // the unsized-to members of each class, for a raw pointer from a dyn payload
    let layout = |t: Ty<'tcx>| if t.is_sized(tcx, cx.env) { cx.tcx.layout_of(cx.env.as_query_input(t)).ok().map(|l| (l.size.bytes(), l.align.bytes())) } else { None };
    if !f.raw_targets.is_empty() {
        for _ in 0..2 {
            let members: Vec<Ty<'tcx>> = uf.0.keys().copied().collect();
            for y in f.raw_targets.iter().copied() {
                for (u, ptr_only) in f.raw_sources.iter().map(|(u, p)| (*u, *p)) {
                    let tie = if u == y { true } else {
                        match (layout(u), layout(y)) {
                            (Some(a), Some(b)) => a == b,
                            // a dyn source: when a type made into its class has the target's layout
                            _ if matches!(u.kind(), ty::Dynamic(..)) && layout(y).is_some() => {
                                if ptr_only { false } else { let r = uf.root(u); members.iter().any(|m| uf.root(*m) == r && layout(*m).is_some() && layout(*m) == layout(y)) }
                            }
                            _ => !ptr_only || !matches!(u.kind(), ty::Dynamic(..)),
                        }
                    };
                    if tie { uf.union(u, y) }
                }
            }
        }
    }
    // bad class root -> the member that made it so, and why
    let mut bad: FxHashMap<Ty<'tcx>, (Ty<'tcx>, String)> = FxHashMap::default();
    for t in &f.observed { let r = uf.root(*t); bad.entry(r).or_insert((*t, f.why.get(t).cloned().unwrap_or_default())); }
    if let Some(s) = start { for t in &all { if !s.contains(t) { let r = uf.root(*t); bad.entry(r).or_insert((*t, "not in the first choice".into())); } } }
    // the drops, with what `dyn` values hold
    let mut members = f.dyn_members.clone();
    loop {
        let mut changed = false;
        for (a, b) in &f.upcasts { let m: Vec<Ty<'tcx>> = members.get(a).map(|m| m.iter().copied().collect()).unwrap_or_default(); let e = members.entry(*b).or_default(); for x in m { changed |= e.insert(x) } }
        if !changed { break }
    }
    let mut consts: FxHashMap<Option<DefId>, Vec<Ty<'tcx>>> = FxHashMap::default();
    for (t, p) in &f.const_vtables { consts.entry(*p).or_default().push(*t) }
    *cx.rc_dyn.borrow_mut() = Some(DynInfo { members, consts });
    let roots: Vec<(Ty<'tcx>, Ty<'tcx>)> = all.iter().map(|t| (*t, uf.root(*t))).collect();
    loop {
        let cand: FxHashSet<Ty<'tcx>> = roots.iter().filter(|(_, r)| !bad.contains_key(r)).map(|(t, _)| *t).collect();
        *cx.rc_free.borrow_mut() = Some(cand.clone());
        let mut changed = false;
        for (t, r) in &roots {
            if !bad.contains_key(r) && cand.contains(t) {
                *cx.dm_trace.borrow_mut() = Some(vec![]);
                if cx.drop_matters(*t) {
                    let p = cx.dm_trace.borrow_mut().take().unwrap_or_default();
                    // the innermost type with the drop, and what holds it
                    let chain: Vec<String> = p.iter().take(4).map(|x| format!("{x}")).collect();
                    bad.insert(*r, (*t, format!("its drop is observable: {}", chain.join(" in "))));
                    changed = true
                }
                *cx.dm_trace.borrow_mut() = None;
            }
        }
        if !changed {
            let why = roots.iter().filter_map(|(t, r)| bad.get(r).map(|(m, w)| (*t, if m == t { w.clone() } else { format!("one allocation with {m}: {w}") }))).collect();
            return (cand, why);
        }
    }
}

/// JS_RC_REPORT: what keeps its counts and why
pub fn report<'tcx>(tcx: TyCtxt<'tcx>, f: &Facts<'tcx>, e: &FxHashSet<Ty<'tcx>>) {
    if std::env::var_os("JS_RC_REPORT").is_none() { return }
    if let Some(o) = &f.off { eprintln!("rc counts: all kept ({o})"); return }
    let why = choose(tcx, f, None).1;
    let mut kept: Vec<String> = f.seen.iter().filter(|t| !e.contains(*t)).map(|t| format!("  {t}{}", why.get(t).map(|w| format!("  ({w})")).unwrap_or_default())).collect();
    kept.sort();
    if std::env::var("JS_RC_REPORT").is_ok_and(|v| v == "2") {
        for (d, m) in &f.dyn_members { eprintln!("dyn member {d:?}: {}", m.iter().map(|x| format!("{x:?}")).collect::<Vec<_>>().join(", ")) }
        for t in &f.seen { if matches!(t.kind(), ty::Dynamic(..)) { eprintln!("dyn payload {t} members {:?} same-text {}", f.dyn_members.get(t).map(|m| m.len()), f.dyn_members.keys().filter(|k| format!("{k}") == format!("{t}")).count()) } }
    }
    let mut skipped: Vec<String> = e.iter().map(|t| format!("  {t}")).collect();
    skipped.sort();
    eprintln!("rc counts skipped for {} payload types:\n{}\nkept for {}:\n{}", skipped.len(), skipped.join("\n"), kept.len(), kept.join("\n"));
}

/// Off by the switch, or when std was built without the patch (`limonite_counted` missing)
pub fn off_reason(tcx: TyCtxt<'_>) -> Option<String> {
    if std::env::var_os("JS_KEEP_RC_COUNTS").is_some() { return Some("JS_KEEP_RC_COUNTS".into()) }
    let Some(rc) = tcx.get_diagnostic_item(rustc_span::sym::Rc) else { return Some("no Rc".into()) };
    let m = tcx.parent(rc);
    if tcx.module_children(m).iter().any(|c| c.ident.name.as_str() == "limonite_counted") { None } else { Some("std built without limonite_counted (build-sysroot.sh)".into()) }
}
