//! MIR -> JavaScript functions.
use crate::js::*;
use crate::rep::{Kind, clean};
use crate::{overlay, tree};
use rustc_abi::{ExternAbi, FIRST_VARIANT, FieldIdx, VariantIdx};
use rustc_data_structures::fx::{FxHashMap, FxHashSet, FxIndexMap};
use rustc_hir::def_id::DefId;
use rustc_middle::mir::{self, *};
use rustc_middle::ty::adjustment::PointerCoercion;
use rustc_middle::ty::{self, Instance, InstanceKind, ShimKind, Ty, TyCtxt};
use rustc_span::{DUMMY_SP, Span};
use std::cell::RefCell;
use std::collections::VecDeque;

pub type R<X> = Result<X, String>;

#[derive(Default, Clone)]
pub struct Class { pub name: String, pub clone: bool, pub set: bool, pub raw: bool, pub variants: Vec<VariantIdx>, /** its fields by byte offset, for pointers into it moved by bytes */ pub offs: bool, /** a static making an empty one, for raw memory written a field at a time */ pub blank: bool }

pub struct Cx<'tcx> {
    pub tcx: TyCtxt<'tcx>,
    pub env: ty::TypingEnv<'tcx>,
    pub kinds: RefCell<FxHashMap<Ty<'tcx>, Kind<'tcx>>>,
    pub hoisted: RefCell<FxHashMap<String, String>>,
    /// every static used, with the name it has in the output
    pub statics: RefCell<Vec<(DefId, String)>>,
    pub defs: RefCell<Vec<(String, E)>>,
    /// thread-local statics and how to give each its initial value again (before each test)
    pub thread_locals: RefCell<Vec<(String, E, bool)>>,
    /// u64/i64 struct fields stored as two 32-bit halves (fields64.rs): name -> signed
    pub split64: RefCell<std::collections::HashMap<String, bool>>,
    pub names: RefCell<FxHashSet<String>>,
    /// (source maps, `JS_SOURCE_MAP`) the Rust locations markers name (`file:line:column`), and each one's number
    pub locs: RefCell<(Vec<String>, rustc_data_structures::fx::FxHashMap<String, usize>)>,
    pub source_map: bool,
    pub fns: RefCell<FxHashMap<Instance<'tcx>, String>>,
    pub queue: RefCell<VecDeque<Instance<'tcx>>>,
    pub classes: RefCell<FxIndexMap<Ty<'tcx>, Class>>,
    pub methods: RefCell<FxHashMap<DefId, String>>,
    pub method_names: RefCell<FxHashSet<String>>,
    /// vtables by type and trait, the trait with its arguments (one type may implement `Put<u32>` and `Put<bool>`)
    pub vtables: RefCell<FxHashMap<(Ty<'tcx>, Option<ty::ExistentialTraitRef<'tcx>>), String>>,
    pub zombies: RefCell<Vec<String>>,
    /// warnings for the program's own code (module.rs `warn_user`): where, and what
    pub warnings: RefCell<Vec<(rustc_span::Span, String)>>,
    pub fmt: RefCell<Option<Ty<'tcx>>>,
    pub loc_ty: RefCell<Option<Ty<'tcx>>>,
    pub imports: RefCell<FxIndexMap<(String, String), String>>,
    pub inits: RefCell<Vec<E>>,
    pub voids: RefCell<FxHashMap<Ty<'tcx>, bool>>,
    /// payloads whose Rc counts are skipped (rcfree.rs); None: all kept
    pub rc_free: RefCell<Option<FxHashSet<Ty<'tcx>>>>,
    /// while choosing them: what `dyn` values may hold
    pub rc_dyn: RefCell<Option<crate::rcfree::DynInfo<'tcx>>>,
    /// what this pass's functions show, for the choice
    pub rc_facts: RefCell<crate::rcfree::Facts<'tcx>>,
    /// a pass that only finds the functions (and what they show): nothing is printed
    pub discover: bool,
    /// TypeIds are shared, one array per type, copies included: no function writes one in place (module.rs `compile`)
    pub share_type_ids: bool,
    /// what this pass's functions show about references to plain values whose address is needed (refaddr.rs)
    pub ref_facts: RefCell<crate::refaddr::Facts<'tcx>>,
    /// the whole program's choice for them (refaddr.rs `plan`), once the functions are known
    pub ref_plan: Option<std::rc::Rc<crate::refaddr::Plan<'tcx>>>,
    pub dm_trace: RefCell<Option<Vec<Ty<'tcx>>>>,
    /// the `Result`s whose kind is being decided (rep.rs, `err_kind`), and whether that came back to them
    pub deciding: RefCell<Vec<(Ty<'tcx>, bool)>>,
}

impl<'tcx> Cx<'tcx> {
    pub fn new(tcx: TyCtxt<'tcx>) -> Self {
        Cx { tcx, env: ty::TypingEnv::fully_monomorphized(), kinds: Default::default(), hoisted: Default::default(), statics: Default::default(), defs: Default::default(), thread_locals: Default::default(), split64: Default::default(), names: Default::default(), fns: Default::default(), queue: Default::default(),
            classes: Default::default(), methods: Default::default(), method_names: Default::default(), vtables: Default::default(), zombies: Default::default(), warnings: Default::default(), fmt: Default::default(), voids: Default::default(), loc_ty: Default::default(), imports: Default::default(), inits: Default::default(),
            rc_free: Default::default(), rc_dyn: Default::default(), rc_facts: Default::default(), discover: false, share_type_ids: false, ref_facts: Default::default(), ref_plan: None, dm_trace: Default::default(), deciding: Default::default(),
            locs: Default::default(), source_map: std::env::var_os("JS_SOURCE_MAP").is_some() }
    }
    /// (source maps) a location's number, for its marker (`JS_SOURCE_MAP`: module.rs writes the table, bin/limonite.mjs
    /// the map)
    pub fn loc_id(&self, loc: String) -> usize {
        let mut l = self.locs.borrow_mut();
        if let Some(i) = l.1.get(&loc) { return *i }
        let i = l.0.len();
        l.0.push(loc.clone());
        l.1.insert(loc, i);
        i
    }
    pub fn fresh(&self, base: &str) -> String {
        let base = if tree::is_reserved(base) { format!("{base}_") } else { base.to_string() };
        let mut n = base.clone(); let mut k = 2;
        while !self.names.borrow_mut().insert(n.clone()) { n = format!("{base}${k}"); k += 1 }
        n
    }
    pub fn hoist(&self, key: &str, base: &str, e: E) -> String {
        if let Some(n) = self.hoisted.borrow().get(key) { return n.clone() }
        let n = self.fresh(&format!("{base}{}", self.defs.borrow().len()));
        self.hoisted.borrow_mut().insert(key.into(), n.clone());
        self.defs.borrow_mut().push((n.clone(), e));
        n
    }
    pub fn short(&self, t: Ty<'tcx>) -> String {
        match t.kind() {
            ty::Adt(a, _) => self.tcx.item_name(a.did()).to_string(),
            ty::Tuple(_) => "Tuple".into(),
            ty::Closure(d, _) | ty::CoroutineClosure(d, _) => format!("{}$env", self.item_base(*d)),
            ty::Coroutine(d, _) => format!("{}$future", self.item_base(self.tcx.parent(*d))),
            ty::Ref(_, i, _) | ty::RawPtr(i, _) => self.short(*i),
            ty::Slice(i) | ty::Array(i, _) => format!("{}s", self.short(*i)),
            _ => clean(&t.to_string(), 0),
        }
    }
    pub fn class(&self, t: Ty<'tcx>) -> String {
        let have = self.classes.borrow().get(&t).map(|c| c.name.clone());
        if let Some(n) = have { return n }
        let name = self.fresh(&self.short(t));
        self.classes.borrow_mut().insert(t, Class { name: name.clone(), ..Class::default() });
        name
    }
    pub fn flag(&self, t: Ty<'tcx>, f: impl FnOnce(&mut Class)) {
        if !self.sized(t) { return }
        let t = self.peel(t);
        if matches!(self.kind(t), Kind::Struct | Kind::EnumClass) { self.class(t); let mut cl = self.classes.borrow_mut(); f(cl.get_mut(&t).unwrap()) }
    }
    /// An address operation's arguments: the pointers, then the pointee's size when it is worth telling (rep.rs `addr_size`)
    /// and whether the pointee is an object that is itself an array's element when it is one (a struct, not a Box or a
    /// reference to one: rt.js `slotOf`)
    /// Whether objects of this type record where they sit when a reference to them is made: the program uses addresses
    /// of it, or of a type it holds in a field (refaddr.rs `Plan::addressed`, docs/STORED.md)
    pub fn addressed(&self, t: Ty<'tcx>) -> bool {
        let Some(p) = self.ref_plan.as_ref() else { return false };
        if p.addressed.is_empty() { return false }
        fn holds<'tcx>(cx: &Cx<'tcx>, set: &FxHashSet<Ty<'tcx>>, t: Ty<'tcx>, depth: u32) -> bool {
            let t = cx.peel(t);
            set.contains(&t) || depth < 4 && matches!(cx.kind(t), Kind::Struct) && cx.sized(t) && cx.fields(t, FIRST_VARIANT).into_iter().any(|(_, ft)| holds(cx, set, ft, depth + 1))
        }
        p.addressed.contains(&t) || holds(self, &p.addressed, t, 0)
    }
    pub fn addr_args(&self, mut a: Vec<E>, pointee: Ty<'tcx>) -> Vec<E> {
        if let Some(n) = self.addr_size(pointee) { a.push(num(n)); if self.ind(pointee) && !self.is_slot(pointee) { a.push(num(1)) } }
        a
    }
    pub fn make_variant(&self, t: Ty<'tcx>, v: VariantIdx, a: Vec<E>) -> E {
        let c = self.class(t);
        { let mut cl = self.classes.borrow_mut(); let vs = &mut cl.get_mut(&t).unwrap().variants; if !vs.contains(&v) { vs.push(v) } }
        let n = t.ty_adt_def().unwrap().variant(v).name.to_string();
        E::Call(b(E::Mem(b(glob(&c)), n)), a)
    }
    pub fn needs_clone(&self, t: Ty<'tcx>) -> bool {
        // (an Err is an object whose value can be changed in place)
        match self.kind(t) { Kind::New(_, i) => self.needs_clone(i), Kind::EnumOpt { ty, .. } => self.needs_clone(ty), Kind::EnumErr { .. } => true, Kind::EnumAny(arms) => arms.iter().any(|a| a.field.is_some_and(|f| self.needs_clone(f.1))), k => k.indirect() }
    }
    /// The value of variant `v` of an `EnumAny` enum `t`, from its value if it has one
    pub fn any_value(&self, t: Ty<'tcx>, v: VariantIdx, a: Vec<E>) -> R<E> {
        let Kind::EnumAny(arms) = self.kind(t) else { unreachable!("any_value of {t}") };
        let arm = arms.iter().find(|x| x.v == v).ok_or("EnumAny variant")?;
        Ok(match arm.field {
            Some(_) => a.into_iter().next().ok_or_else(|| format!("variant {} of {t} without its value", v.as_u32()))?,
            None if arm.cats == crate::rep::cat::NULL => E::Null,
            None => self.discr(t, v),
        })
    }
    /// Is `e`, a value of an `EnumAny` enum, one of the JS values in `cats`? Never asked of any other object, which is
    /// the last arm (rep.rs `any_kind` orders them), and has no test of its own.
    pub fn any_test(&self, cats: u8, e: &E) -> E {
        use crate::rep::cat::*;
        debug_assert!(cats & OBJ == 0);
        let ty = |n: &str| bin("===", E::Un("typeof", b(e.clone())), E::Str(n.into()));
        let mut tests = vec![];
        if cats & NULL != 0 { tests.push(bin("===", e.clone(), E::Null)) }
        if cats & BOOL != 0 { tests.push(ty("boolean")) }
        if cats & NUM != 0 { tests.push(ty("number")) }
        if cats & BIG != 0 { tests.push(ty("bigint")) }
        if cats & DYN != 0 { tests.push(call("$isDyn", vec![e.clone()])) }
        tests.into_iter().reduce(|x, y| bin("||", x, y)).unwrap_or(E::Bool(false))
    }
    /// What `f` gives for the variant `e` is, `e` a value of the `EnumAny` enum `t`: the arms' tests, in order, as
    /// conditionals
    pub fn any_match(&self, t: Ty<'tcx>, e: &E, f: &mut dyn FnMut(&crate::rep::Arm<'tcx>) -> E) -> E {
        let Kind::EnumAny(arms) = self.kind(t) else { unreachable!("any_match of {t}") };
        let mut out = f(arms.last().unwrap());
        for a in arms.iter().rev().skip(1) {
            let (x, c) = (f(a), self.any_test(a.cats, e));
            if x == out { continue }
            out = match out {
                // (the variants without a value kept as numbers: one test for all of them)
                E::Cond(c2, x2, y) if *c2 == c && *x2 == x => E::Cond(c2, x2, y),
                // the same result as the next test's: either test
                E::Cond(c2, x2, y) if *x2 == x => E::Cond(b(bin("||", c, *c2)), x2, y),
                out => E::Cond(b(c), b(x), b(out)),
            };
        }
        out
    }
    /// The discriminant of `e`, a value of the `EnumAny` enum `t`: a variant without a value kept as a number is that number
    pub fn any_discr(&self, t: Ty<'tcx>, e: &E) -> E {
        self.any_match(t, e, &mut |a| if a.field.is_none() && a.cats == crate::rep::cat::NUM { e.clone() } else { self.discr(t, a.v) })
    }
    /// `Err(e)` of `Result` type `t` (an EnumErr): a `$ErrD` when the value is an aggregate it owns, which a generic copy
    /// of a Copy Result (rt.js `dup`) then copies too
    pub fn make_err(&self, t: Ty<'tcx>, e: E) -> E {
        let Kind::EnumErr { errty, .. } = self.kind(t) else { unreachable!("make_err of {t}") };
        call(if self.needs_clone(errty) { self.flag_clone(errty); "$errD" } else { "$err" }, vec![e])
    }
    /// A trait object pointer of type `t` from its data pointer and vtable: for `dyn Fn`/`dyn FnMut`, the function
    pub fn dyn_ptr(&self, t: Ty<'tcx>, p: E, vt: E) -> E {
        match self.fn_dyn(t) { Some(m) => call("$fnDyn", if m == 0 { vec![p, vt] } else { vec![p, vt, num(m)] }), None => E::New("Dyn".into(), vec![p, vt]) }
    }
    /// The value of variant `v` of an enum, from its live fields' values (an enum constructor, a shim's result).
    pub fn variant_value(&self, t: Ty<'tcx>, v: VariantIdx, a: Vec<E>) -> R<E> {
        Ok(match self.kind(t) {
            Kind::Void => E::Undef,
            Kind::New(..) => a.into_iter().next().unwrap_or(E::Undef),
            Kind::EnumNum => self.discr(t, v),
            Kind::EnumOpt { some, .. } => if v == some { a.into_iter().next().unwrap_or(E::Undef) } else { E::Null },
            Kind::EnumErr { ok, .. } => { let x = a.into_iter().next().ok_or("Result without its value")?; if v == ok { x } else { self.make_err(t, x) } }
            Kind::EnumAny(_) => self.any_value(t, v, a)?,
            Kind::EnumClass if !matches!(t.kind(), ty::Coroutine(..)) => self.make_variant(t, v, a),
            Kind::Struct => E::New(self.class(t), a),
            k => return Err(format!("variant {} of {t} ({k:?})", v.as_u32())),
        })
    }
    pub fn clone_e(&self, t: Ty<'tcx>, e: E) -> E {
        // (a shared TypeId: the copy is the same array, `share_type_ids`)
        if self.share_type_ids && self.is_type_id(t) { return e }
        match self.kind(t) {
            Kind::New(_, i) => self.clone_e(i, e),
            Kind::EnumOpt { ty, .. } if self.needs_clone(ty) => { let c = self.clone_e(ty, e.clone()); E::Cond(b(bin("===", e, E::Null)), b(E::Null), b(c)) }
            Kind::EnumErr { okty, errty, .. } => { let ok = self.clone_e(okty, e.clone()); E::Cond(b(is_err(e.clone())), b(self.make_err(t, self.clone_e(errty, mem(e, "e")))), b(ok)) }
            Kind::EnumAny(_) if self.needs_clone(t) => self.any_match(t, &e, &mut |a| match a.field { Some((_, ft)) => self.clone_e(ft, e.clone()), None => e.clone() }),
            Kind::Struct | Kind::EnumClass => {
                if matches!(e, E::New(..)) { return e }
                // a small plain struct is copied field by field, which usually disappears
                if let (Kind::Struct, E::Var(_)) = (self.kind(t), &e) {
                    let fs: Vec<(String, Ty<'tcx>)> = self.fields(t, FIRST_VARIANT).into_iter().filter(|f| !self.void(f.1)).collect();
                    if fs.len() <= 3 && fs.iter().all(|f| !self.needs_clone(f.1)) { return E::New(self.class(t), fs.iter().map(|f| mem(e.clone(), &f.0)).collect()) }
                }
                self.flag_clone(t); mcall(e, "$clone", vec![])
            }
            Kind::Vec(_) | Kind::SliceIter(_) => mcall(e, "$clone", vec![]),
            Kind::Arr(el, _) => if self.needs_clone(el) { self.flag_clone(el); call("$cloneArr", vec![e]) } else { mcall(e, "slice", vec![]) },
            _ => e,
        }
    }
    pub fn flag_clone(&self, t: Ty<'tcx>) {
        match self.kind(t) {
            Kind::New(_, i) => self.flag_clone(i),
            Kind::EnumOpt { ty, .. } => self.flag_clone(ty),
            Kind::EnumErr { okty, errty, .. } => { self.flag_clone(okty); self.flag_clone(errty) }
            Kind::EnumAny(arms) => for a in arms { if let Some((_, ft)) = a.field { self.flag_clone(ft) } },
            Kind::Arr(e, _) => self.flag_clone(e),
            Kind::Struct | Kind::EnumClass => {
                self.class(t);
                let was = { let mut c = self.classes.borrow_mut(); std::mem::replace(&mut c.get_mut(&t).unwrap().clone, true) };
                if was { return }
                let vs: Vec<VariantIdx> = if let ty::Adt(a, _) = t.kind() { a.variants().indices().collect() } else { vec![FIRST_VARIANT] };
                for v in vs { for (_, f) in self.fields(t, v) { if self.sized(f) { self.flag_clone(f) } } }
            }
            _ => {}
        }
    }
    /// A warning at the program's own code (none for std's and dependencies', which only throw if they run)
    pub fn warn_user(&self, span: rustc_span::Span, msg: String) -> bool {
        match crate::warn::user_span(self.tcx, span) { Some(s) => { self.warnings.borrow_mut().push((s, msg)); true } None => false }
    }
    pub fn flag_raw(&self, t: Ty<'tcx>) { self.flag(t, |c| c.raw = true); self.flag_set(t); self.flag_clone(t) }
    /// A class written in place (`$set`), and the classes of its struct fields, which its `$set` writes in place too
    /// (module.rs): a pointer into a field sees a write of the whole
    pub fn flag_set(&self, t: Ty<'tcx>) {
        let t = self.peel(t);
        if !self.sized(t) || !matches!(self.kind(t), Kind::Struct | Kind::EnumClass) { return }
        let had = self.classes.borrow().get(&t).is_some_and(|c| c.set);
        self.flag(t, |c| c.set = true);
        if had || !matches!(self.kind(t), Kind::Struct) { return }
        for (_, ft) in self.fields(t, rustc_abi::FIRST_VARIANT) { if matches!(self.kind(self.peel(ft)), Kind::Struct) && !self.is_type_id(ft) { self.flag_set(ft) } }
    }

    // ---------------- names
    pub fn item_base(&self, d: DefId) -> String {
        let tcx = self.tcx;
        // an async fn's body, which polls it
        if tcx.is_coroutine(d) { return format!("{}$poll", self.item_base(tcx.parent(d))) }
        if tcx.is_closure_like(d) { return format!("{}$closure", self.item_base(tcx.parent(d))) }
        let n = tcx.opt_item_name(d).map(|s| s.to_string()).unwrap_or_else(|| "anon".into());
        if let Some(p) = tcx.opt_parent(d) {
            if matches!(tcx.def_kind(p), rustc_hir::def::DefKind::Impl { .. }) {
                let st = tcx.type_of(p).instantiate_identity().skip_norm_wip();
                return format!("{}${n}", self.short(st));
            }
        }
        n
    }
    pub fn fn_name(&self, i: Instance<'tcx>) -> String {
        if let Some(n) = self.fns.borrow().get(&i) { return n.clone() }
        let base = match i.def {
            InstanceKind::Shim(ShimKind::DropGlue(_, Some(t))) => format!("drop${}", self.short(t)),
            _ => self.item_base(i.def_id()),
        };
        let n = self.fresh(&clean(&base, 0));
        self.fns.borrow_mut().insert(i, n.clone());
        self.queue.borrow_mut().push_back(i);
        n
    }
    pub fn method(&self, d: DefId) -> String {
        if let Some(n) = self.methods.borrow().get(&d) { return n.clone() }
        let base = self.tcx.item_name(d).to_string();
        let mut n = base.clone(); let mut k = 2;
        while !self.method_names.borrow_mut().insert(n.clone()) { n = format!("{base}${k}"); k += 1 }
        self.methods.borrow_mut().insert(d, n.clone());
        n
    }
    pub fn vtable(&self, t: Ty<'tcx>, principal: Option<ty::PolyExistentialTraitRef<'tcx>>) -> R<E> {
        let key = (t, principal.map(|p| self.tcx.erase_and_anonymize_regions(self.tcx.instantiate_bound_regions_with_erased(p))));
        if let Some(n) = self.vtables.borrow().get(&key) { return Ok(glob(n)) }
        let mut f: Vec<(String, E)> = vec![];
        let name = self.fresh(&format!("{}${}", self.short(t), principal.map(|p| self.tcx.item_name(p.skip_binder().def_id).to_string()).unwrap_or("Any".into())));
        self.vtables.borrow_mut().insert(key, name.clone());
        if self.drop_matters(t) { f.push(("$drop".into(), glob(&self.fn_name(Instance::resolve_drop_glue(self.tcx, t))))) }
        let l = self.layout(t);
        f.push(("$size".into(), num(l.size.bytes() as u32)));
        f.push(("$align".into(), num(l.align.bytes() as u32)));
        if self.ind(t) { f.push(("$ind".into(), E::Bool(true))) }
        if let Some(p) = principal {
            let tr = self.tcx.instantiate_bound_regions_with_erased(p).with_self_ty(self.tcx, t);
            let tr = self.tcx.erase_and_anonymize_regions(tr);
            let mut pos = 0;
            let li = self.tcx.lang_items();
            for e in self.tcx.vtable_entries(tr) {
                if let ty::VtblEntry::Method(i) = e {
                    let d = i.def_id();
                    // the trait method this entry implements
                    let td = if self.tcx.fn_trait_kind_from_def_id(p.skip_binder().def_id).is_some() {
                        let tr = [li.fn_once_trait(), li.fn_mut_trait(), li.fn_trait()][pos].unwrap();
                        self.tcx.associated_items(tr).in_definition_order().find(|i| i.is_fn()).unwrap().def_id
                    } else if self.tcx.is_coroutine(d) {
                        // an async block as `dyn Future` (or a coroutine as its trait): the body is the trait's method
                        self.tcx.associated_items(p.skip_binder().def_id).in_definition_order().find(|i| i.is_fn()).map(|i| i.def_id).ok_or("coroutine trait method")?
                    } else { self.tcx.trait_item_of(d).unwrap_or(d) };
                    pos += 1;
                    let m = self.method(td);
                    let callee = glob(&self.fn_name(*i));
                    // self by value or not represented at all: adapt
                    let sig = self.tcx.fn_sig(td).instantiate_identity().skip_norm_wip().skip_binder();
                    let by_ref = sig.inputs().first().is_some_and(|s| matches!(s.kind(), ty::Ref(_, _, m) if m.is_not()));
                    let by_ref = by_ref || self.fn_closure(*i);
                    let e = if self.void(t) { call("$vtVoid", vec![callee]) }
                        else if by_ref && matches!(self.kind(Ty::new_imm_ref(self.tcx, self.tcx.lifetimes.re_erased, t)), Kind::RefVal(_)) { call("$vtVal", vec![callee]) }
                        else { callee };
                    f.push((m, e));
                }
            }
        }
        self.defs.borrow_mut().push((name.clone(), E::Obj(f)));
        Ok(glob(&name))
    }
    pub fn static_ptr(&self, d: DefId) -> R<E> {
        // an `extern` static has no value here: it belongs to code the JS output does not have
        if self.tcx.is_foreign_item(d) { return Err(format!("extern static {}", overlay::path(self.tcx, d))) }
        let key = format!("static {d:?}");
        if let Some(n) = self.hoisted.borrow().get(&key) { return Ok(glob(n)) }
        // a `thread_local!`'s storage is named after the thread-local, not std's `__RUST_STD_INTERNAL_VAL`
        let mut base = self.tcx.item_name(d).to_string();
        if base.starts_with("__RUST_STD_INTERNAL") {
            let mut p = self.tcx.opt_parent(d);
            while let Some(q) = p { if matches!(self.tcx.def_kind(q), rustc_hir::def::DefKind::Const { .. } | rustc_hir::def::DefKind::Static { .. }) { if let Some(n) = self.tcx.opt_item_name(q) { base = n.to_string() } break } p = self.tcx.opt_parent(q) }
        }
        let name = self.fresh(&base);
        self.hoisted.borrow_mut().insert(key, name.clone());
        self.statics.borrow_mut().push((d, name.clone()));
        crate::js::STATICS.with(|s| s.borrow_mut().insert(name.clone()));
        let t = self.tcx.type_of(d).instantiate_identity().skip_norm_wip();
        let t = self.tcx.normalize_erasing_regions(self.env, ty::Unnormalized::new_wip(t));
        let a = self.tcx.eval_static_initializer(d).map_err(|_| "static initializer".to_string())?;
        let id = self.tcx.reserve_and_set_memory_alloc(a);
        let v = self.decode(&crate::consts::Src::Alloc(id, 0), 0, t)?;
        // a thread-local (std's storage for `thread_local!` on this target): its initial value, to give it again before
        // each test
        if t.ty_adt_def().is_some_and(|a| { let p = overlay::path(self.tcx, a.did()); p.ends_with("thread_local::no_threads::EagerStorage") || p.ends_with("thread_local::no_threads::LazyStorage") }) {
            if self.ind(t) { self.flag_set(t) }
            self.thread_locals.borrow_mut().push((name.clone(), v.clone(), self.ind(t)));
        }
        let e = if self.ind(t) { v } else { E::New("Cell".into(), vec![v]) };
        self.defs.borrow_mut().push((name.clone(), e));
        Ok(glob(&name))
    }

    pub fn fn_closure(&self, i: Instance<'tcx>) -> bool { matches!(i.def, InstanceKind::Item(d) if self.tcx.is_closure_like(d) && matches!(self.tcx.type_of(d).skip_binder().kind(), ty::Closure(..))) && matches!(i.args.as_closure().kind_ty().to_opt_closure_kind(), Some(ty::ClosureKind::Fn)) }
    /// Are the counts of `Rc<T, A>` skipped (rcfree.rs)?
    pub fn rc_uncounted(&self, t: Ty<'tcx>, alloc: Option<Ty<'tcx>>) -> bool {
        if alloc.is_some_and(|a| !matches!(a.peel_refs().kind(), ty::Adt(g, _) if overlay::path(self.tcx, g.did()) == "alloc::alloc::Global")) { return false }
        self.rc_free.borrow().as_ref().is_some_and(|s| s.contains(&t))
    }
    /// Does dropping a value of this type do anything a program can see?
    pub fn drop_matters(&self, t: Ty<'tcx>) -> bool { self.dm(t, &mut FxHashSet::default()) }
    fn dm(&self, t: Ty<'tcx>, seen: &mut FxHashSet<Ty<'tcx>>) -> bool {
        let r = self.dm1(t, seen);
        // (JS_RC_REPORT: the types from the one with the observable drop out)
        if r { if let Some(p) = self.dm_trace.borrow_mut().as_mut() { p.push(t) } }
        r
    }
    fn dm1(&self, t: Ty<'tcx>, seen: &mut FxHashSet<Ty<'tcx>>) -> bool {
        if !seen.insert(t) || !t.needs_drop(self.tcx, self.env) { return false }
        match t.kind() {
            ty::Adt(a, args) => {
                let p = if a.did().is_local() { String::new() } else { overlay::path(self.tcx, a.did()) };
                match p.as_str() {
                    "alloc::boxed::Box" | "alloc::vec::Vec" | "alloc::vec::into_iter::IntoIter" | "core::array::iter::IntoIter" | "alloc::collections::vec_deque::VecDeque" => return self.dm(args.types().next().unwrap(), seen),
                    "hashbrown::raw::RawTable" | "hashbrown::raw::RawIntoIter" | "alloc::collections::btree::map::BTreeMap" | "alloc::collections::btree::map::IntoIter" =>
                        return args.types().any(|t| self.dm(t, seen)),
                    "alloc::raw_vec::RawVec" | "alloc::raw_vec::RawVecInner" => return false,
                    // an Rc whose counts are skipped (rcfree.rs): its drop does nothing
                    "alloc::rcs::rc::Rc" | "alloc::rcs::rc::Weak" if self.rc_uncounted(args.type_at(0), args.types().nth(1)) => return false,
                    _ => {}
                }
                if a.has_dtor(self.tcx) { return true }
                a.variants().iter().any(|v| v.fields.iter().any(|f| self.dm(self.field_ty(f, *args), seen)))
            }
            ty::Tuple(ts) => ts.iter().any(|t| self.dm(t, seen)),
            ty::Array(e, _) | ty::Slice(e) => self.dm(*e, seen),
            ty::Closure(_, a) => a.as_closure().upvar_tys().iter().any(|t| self.dm(t, seen)),
            // while choosing the Rc payloads: what the dyn value may be
            ty::Dynamic(..) => {
                let m = self.rc_dyn.borrow().as_ref().map(|d| d.of(t));
                match m { Some(Some(m)) => m.into_iter().any(|c| self.dm(c, seen)), _ => true }
            }
            _ => true,
        }
    }
}

// ---------------------------------------------------------------- one function
// whether the pointer cast being lowered is to or from a `*const` (a read-only byte view may hand out copies)
thread_local! { static CAST_RO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// sets CAST_RO for one cast and puts the previous value back afterwards
struct RoGuard(bool);
impl RoGuard { fn set(v: bool) -> RoGuard { RoGuard(CAST_RO.with(|c| c.replace(v))) } }
impl Drop for RoGuard { fn drop(&mut self) { CAST_RO.with(|c| c.set(self.0)) } }
pub struct F<'a, 'tcx> { pub cx: &'a Cx<'tcx>, pub body: Body<'tcx>, pub loc: Vec<Option<V>>, pub split: FxHashMap<Local, (V, V)>, pub f: Func, pub cur: Vec<S>, bare: FxHashSet<Local>, caller: Option<V>, discr_of: FxHashMap<Local, Ty<'tcx>>, at: Location, dead_after: FxHashSet<(Location, Local)>, /** the Promise of the last `()`-returning JS async call */ pub promise: Option<V>, /** references to plain values chosen to keep a pointer (refaddr.rs) */ side_set: FxHashSet<Local>, /** this function's parameters that receive a pointer, and whether it returns one, instead of the value (refaddr.rs plan) */ ptr_params: FxHashSet<usize>, ptr_ret: bool, /** references to plain values (kept as the value) whose address is taken: a variable with their pointer */ addr_of: FxHashMap<Local, V>, /** tuples built once from their elements, for `rust-call` arguments (refaddr.rs `Defs::tuples`) */ tuples: FxHashMap<Local, Vec<crate::refaddr::Src>>, /** fields of local aggregates whose reference keeps a pointer (refaddr.rs `Node::Field`), and a variable with it */ field_set: FxHashSet<(Local, FieldIdx)>, field_side: FxHashMap<(Local, FieldIdx), V>, /** raw pointers to fields made as a `SubField` (refaddr.rs `Defs::raw_fields`) */ raw_fields: FxHashSet<Local>, /** aggregate locals a raw pointer is made to (or into), never moved out whole: assigned whole in place (`whole_in_place`) */ inplace: FxHashSet<Local> }
#[derive(Clone, Debug)]
pub struct Pl<'tcx> { pub e: E, pub ty: Ty<'tcx>, pub variant: Option<VariantIdx> }

impl<'a, 'tcx> F<'a, 'tcx> {
    /// (source maps) a marker where the Rust line `span` starts, when it is not the line `last` (a block's markers
    /// follow its lines); a macro's code is where the macro was called
    fn mark(&mut self, span: rustc_span::Span, last: &mut Option<(String, usize)>) {
        if !self.cx.source_map { return }
        let span = if span.from_expansion() { span.source_callsite() } else { span };
        if span.is_dummy() { return }
        let l = self.cx.tcx.sess.source_map().lookup_char_pos(span.lo());
        let file = l.file.name.prefer_remapped_unconditionally().to_string();
        if last.as_ref().is_some_and(|(f, n)| *f == file && *n == l.line) { return }
        let id = self.cx.loc_id(format!("{file}:{}:{}", l.line, l.col.0));
        *last = Some((file, l.line));
        self.cur.push(S::Expr(E::Inline(vec![Part::Lit(format!("/*@@{id}*/"))])));
    }
}

/// A C math function and its JS equivalent, and whether it is the f32 form. (`exp2` has no Math function: `2 ** x`.)
fn libm(n: &str) -> Option<(&'static str, bool)> {
    const F: &[&str] = &["tan", "sin", "cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "exp", "expm1",
        "exp2", "log", "log1p", "log2", "log10", "pow", "cbrt", "hypot"];
    let (base, f32) = match n.strip_suffix('f') { Some(b) if F.contains(&b) => (b, true), _ => (n, false) };
    F.iter().find(|f| **f == base).map(|f| (*f, f32))
}
/// `$setArr` takes the pointer, so a pointer that copies out on reads (`BlkArr`) can take the write
fn unarr(e: E) -> E { match e { E::Call(f, mut a) if *f == glob("$arr") && a.len() == 1 => a.remove(0), e => e } }
pub fn wrap(e: E, k: &Kind<'_>) -> E {
    match k {
        Kind::Num(32, true, false) => bin("|", e, num(0)),
        Kind::Num(32, false, _) => bin(">>>", e, num(0)),
        Kind::Num(16, false, _) => bin("&", e, num(65535)),
        Kind::Num(8, false, _) => bin("&", e, num(255)),
        Kind::Num(16, true, _) => bin(">>", bin("<<", e, num(16)), num(16)),
        Kind::Num(8, true, _) => bin(">>", bin("<<", e, num(24)), num(24)),
        Kind::Num(32, _, true) => call("Math.fround", vec![e]),
        Kind::Big(n, s) => call(if *s { "BigInt.asIntN" } else { "BigInt.asUintN" }, vec![num(*n), e]),
        _ => e,
    }
}

impl<'a, 'tcx> F<'a, 'tcx> {
    pub fn tmp(&mut self) -> V { self.f.vars.push(VarInfo::default()); self.f.vars.len() - 1 }
    /// `e`, or a variable holding it, to be read more than once: a variable, or a chain of field reads from one
    pub fn stable(&mut self, e: E) -> E {
        fn plain(e: &E) -> bool { match e { E::Var(_) | E::Glob(_) => true, E::Mem(x, _) => plain(x), _ => false } }
        if plain(&e) { e } else { let v = self.tmp(); self.cur.push(S::Assign(E::Var(v), e)); E::Var(v) }
    }
    pub fn ty(&self, l: Local) -> Ty<'tcx> { self.body.local_decls[l].ty }
    pub fn local(&self, l: Local) -> E {
        match self.loc[l.as_usize()] { None => E::Undef, Some(v) => if self.f.vars[v].cell { mem(E::Var(v), "$v") } else { E::Var(v) } }
    }
    /// The source location a call passes (`file:line:column`, as `Location` prints), or the caller's
    /// (`#[track_caller]`). `-Zlocation-detail` leaves out what rustc leaves out: `<redacted>` for the file, 0 for a
    /// line or column (rustc's caller_location), so a build that asks for it prints what its native build prints.
    pub fn loc_str(&self, si: SourceInfo) -> E {
        let tcx = self.cx.tcx;
        let d = tcx.sess.opts.unstable_opts.location_detail;
        let mk = |span: Span| {
            let top = span.ctxt().outer_expn().expansion_cause().unwrap_or(span);
            let l = tcx.sess.source_map().lookup_char_pos(top.lo());
            let name = if d.file { l.file.name.prefer_remapped_unconditionally().to_string() } else { "<redacted>".into() };
            E::Str(format!("{}:{}:{}", name, if d.line { l.line } else { 0 }, if d.column { l.col.0 + 1 } else { 0 }))
        };
        self.body.caller_location_span(si, self.caller.map(E::Var), tcx, mk)
    }

    // ---------------- places
    pub fn place(&self, p: &Place<'tcx>) -> R<Pl<'tcx>> { self.place_n(p.local, p.projection) }
    fn place_n(&self, l: Local, proj: &[PlaceElem<'tcx>]) -> R<Pl<'tcx>> {
        let cx = self.cx;
        if let Some((x, y)) = self.split.get(&l) {
            if let Some(ProjectionElem::Field(i, t)) = proj.first() { if proj.len() == 1 { return Ok(Pl { e: E::Var(if i.as_usize() == 0 { *x } else { *y }), ty: *t, variant: None }) } }
            return Err("split local".into());
        }
        let mut pl = Pl { e: self.local(l), ty: self.ty(l), variant: None };
        for (n, el) in proj.iter().enumerate() {
            pl = match el {
                ProjectionElem::Deref => {
                    let inner = pl.ty.builtin_deref(true).ok_or_else(|| format!("deref of {}", pl.ty))?;
                    let e = match cx.kind(pl.ty) {
                        Kind::Void => E::Undef,
                        Kind::RefVal(_) | Kind::Slice(_) | Kind::Dyn => pl.e,
                        Kind::Ref(_) => if cx.ind(inner) && !cx.is_slot(inner) { pl.e } else if matches!(self.k(inner), Kind::Arr(..)) { call("$arr", vec![pl.e]) } else { if cx.ind(inner) { cx.flag_raw(inner) } deref(pl.e) },
                        Kind::Raw(_) => if !cx.sized(inner) { if n == 0 && self.bare.contains(&l) { pl.e } else { call("$obj", vec![pl.e]) } } else if cx.void(inner) { E::Undef } else if n == 0 && self.bare.contains(&l) { pl.e } else if matches!(cx.kind(cx.peel(inner)), Kind::Arr(..)) { call("$arr", vec![pl.e]) } else { if cx.ind(inner) { cx.flag_raw(inner) } deref(pl.e) },
                        k => return Err(format!("deref of {} ({k:?})", pl.ty)),
                    };
                    Pl { e, ty: inner, variant: None }
                }
                ProjectionElem::Field(i, t) => { let e = self.field(&pl, *i, *t)?; Pl { e, ty: *t, variant: None } }
                ProjectionElem::Downcast(_, v) => Pl { variant: Some(*v), ..pl },
                ProjectionElem::Index(i) => self.index(pl, self.local(*i))?,
                ProjectionElem::ConstantIndex { offset, from_end, .. } => {
                    let i = if *from_end { bin("-", self.len_of(&pl)?, num(*offset as u32)) } else { num(*offset as u32) };
                    self.index(pl, i)?
                }
                ProjectionElem::Subslice { from, to, from_end } => match pl.ty.kind() {
                    ty::Array(el, n) => {
                        let n = n.try_to_target_usize(cx.tcx).unwrap_or(0);
                        let to = if *from_end { n - to } else { *to };
                        let m = if cx.storage(*el) == "Array" { "slice" } else { "subarray" };
                        Pl { e: mcall(pl.e, m, vec![num(*from as u32), num(to as u32)]), ty: Ty::new_array(cx.tcx, *el, to - from), variant: None }
                    }
                    _ => {
                        let len = self.len_of(&pl)?;
                        let n = if *from_end { bin("-", len, num((from + to) as u32)) } else { num((to - from) as u32) };
                        Pl { e: E::New("Slice".into(), vec![mem(pl.e.clone(), "b"), bin("+", mem(pl.e, "o"), num(*from as u32)), n]), ty: pl.ty, variant: None }
                    }
                },
                ProjectionElem::OpaqueCast(t) | ProjectionElem::UnwrapUnsafeBinder(t) => Pl { ty: *t, ..pl },
                _ => return Err("place projection".into()),
            };
        }
        Ok(pl)
    }
    pub fn len_of(&self, pl: &Pl<'tcx>) -> R<E> { Ok(match pl.ty.kind() { ty::Array(_, n) => num(n.try_to_target_usize(self.cx.tcx).unwrap_or(0) as u32), _ => mem(pl.e.clone(), "len") }) }
    fn index(&self, pl: Pl<'tcx>, i: E) -> R<Pl<'tcx>> {
        Ok(match pl.ty.kind() {
            ty::Array(el, _) => Pl { e: if self.cx.void(*el) { E::Undef } else { idx(pl.e, i) }, ty: *el, variant: None },
            ty::Slice(el) => Pl { e: if self.cx.void(*el) { E::Undef } else { idx(mem(pl.e.clone(), "b"), bin("+", mem(pl.e, "o"), i)) }, ty: *el, variant: None },
            _ => return Err(format!("index into {}", pl.ty)),
        })
    }
    pub(crate) fn field(&self, pl: &Pl<'tcx>, i: FieldIdx, t: Ty<'tcx>) -> R<E> {
        let cx = self.cx;
        if cx.sized(t) && cx.void(t) { return Ok(E::Undef) }
        if !cx.sized(pl.ty) {
            if cx.newtype_tail(pl.ty) || cx.newtype_field(pl.ty, i.as_usize()) { return Ok(pl.e.clone()) }
            let fs = cx.fields(pl.ty, FIRST_VARIANT);
            let n = &fs[i.as_usize()].0;
            let dynamic = matches!(cx.tcx.struct_tail_for_codegen(pl.ty, cx.env).kind(), ty::Dynamic(..));
            return Ok(match (dynamic, cx.sized(t)) {
                (false, true) => mem(pl.e.clone(), n), (false, false) => call("$tail", vec![pl.e.clone(), E::Str(n.clone())]),
                (true, true) => mem(mem(pl.e.clone(), "p"), n),
                // the closure in an `Rc<dyn Fn>`: its function, made once for the Rc's pointer
                (true, false) => match cx.fn_dyn_pointee(t) {
                    // (`value`, an RcInner's field, and Fn are the defaults)
                    Some(m) => call("$dynTailFn", match (n.as_str(), m) { ("value", 0) => vec![pl.e.clone()], (_, 0) => vec![pl.e.clone(), E::Str(n.clone())], _ => vec![pl.e.clone(), E::Str(n.clone()), num(m)] }),
                    // a struct holding the trait object (`RcInner<RefCell<dyn T>>`'s value) is an object, whatever the
                    // vtable's type is; the trait object itself (or a wrapper kept as it) is what the vtable says
                    None if !matches!(t.kind(), ty::Dynamic(..)) && !cx.newtype_tail(t) => call("$dynTail", vec![pl.e.clone(), E::Str(n.clone()), E::Bool(true)]),
                    None => call("$dynTail", vec![pl.e.clone(), E::Str(n.clone())]),
                },
            });
        }
        if cx.byte_union(pl.ty) {
            let ft = cx.peel(t);
            let view = |c: &str, n: u64| E::New(c.into(), vec![mem(pl.e.clone(), "buffer"), mem(pl.e.clone(), "byteOffset"), num(n as u32)]);
            return Ok(match cx.kind(ft) {
                Kind::Arr(e, m) => view(cx.storage(e), m),
                // (a 128-bit member: its 16 bytes as a BigInt, read and written through `$v`)
                Kind::Big(128, sg) => mem(call("$u128At", vec![pl.e.clone(), E::Bool(sg)]), "$v"),
                Kind::Num(..) | Kind::Big(..) => idx(view(cx.storage(ft), 1), num(0)),
                // (a struct member: a view whose fields are the bytes', rt.js `$structAt`)
                Kind::Struct => { let l = self.byte_layout(ft, 0).ok_or_else(|| format!("union member {ft} as bytes"))?; cx.flag_clone(ft); call("$structAt", vec![pl.e.clone(), num(0), l]) }
                _ => E::Undef,
            });
        }
        if let (Some(_), Kind::Arr(e, _)) = (cx.flat_array(pl.ty), cx.kind(pl.ty)) {
            let es = cx.layout(e).size.bytes();
            let at = (cx.layout(pl.ty).fields.offset(i.as_usize()).bytes() / es) as u32;
            return Ok(match cx.kind(t) {
                Kind::Arr(_, m) => if at == 0 && cx.layout(t).size == cx.layout(pl.ty).size { pl.e.clone() } else { mcall(call("$arr", vec![pl.e.clone()]), "subarray", vec![num(at), num(at + m as u32)]) },
                _ => idx(call("$arr", vec![pl.e.clone()]), num(at)),
            });
        }
        Ok(match cx.kind(pl.ty) {
            Kind::New(j, _) => if i == j { pl.e.clone() } else { E::Undef },
            Kind::EnumOpt { .. } => pl.e.clone(),
            Kind::EnumErr { ok, .. } => if pl.variant.ok_or("Result field without variant")? == ok { pl.e.clone() } else { mem(pl.e.clone(), "e") },
            // (the only value a variant holds is the enum's value)
            Kind::EnumAny(_) => pl.e.clone(),
            Kind::Struct => mem(pl.e.clone(), &cx.fields(pl.ty, FIRST_VARIANT)[i.as_usize()].0),
            // a coroutine: without a variant, one of the values it was made from; in a state, a saved local
            Kind::EnumClass if matches!(pl.ty.kind(), ty::Coroutine(..)) => match pl.variant {
                None => mem(pl.e.clone(), &cx.coro_upvars(pl.ty).get(i.as_usize()).ok_or("coroutine upvar")?.0),
                Some(v) => mem(pl.e.clone(), &cx.fields(pl.ty, v).get(i.as_usize()).ok_or("coroutine saved local")?.0),
            },
            Kind::EnumClass => mem(pl.e.clone(), &cx.fields(pl.ty, pl.variant.ok_or("enum field without variant")?)[i.as_usize()].0),
            Kind::Vec(_) => if i.as_usize() == 0 { pl.e.clone() } else { mem(pl.e.clone(), "len") },
            // for zero-sized elements std keeps the remaining count in the end pointer's address
            Kind::SliceIter(e) if cx.sized(e) && cx.layout(e).size.bytes() == 0 && matches!(cx.fields(pl.ty, FIRST_VARIANT)[i.as_usize()].0.as_str(), "end" | "end_or_len") => mem(pl.e.clone(), "zlen"),
            Kind::SliceIter(_) => match cx.fields(pl.ty, FIRST_VARIANT)[i.as_usize()].0.as_str() {
                "ptr" => mem(pl.e.clone(), "ptr"), "end" | "end_or_len" => mem(pl.e.clone(), "end"),
                "buf" => E::Ref(b(idx(mem(pl.e.clone(), "b"), num(0)))), "cap" => mem(pl.e.clone(), "e"),
                n => return Err(format!("field {n} of {}", pl.ty)),
            },
            Kind::Ref(_) | Kind::Raw(_) | Kind::Slice(_) | Kind::Dyn => pl.e.clone(), // Box internals
            // a value with no bytes (`ManuallyDrop<[T; 0]>`): its field is just as empty
            Kind::Void => cx.blank(t),
            k => return Err(format!("field {} of {} ({k:?})", i.as_usize(), pl.ty)),
        })
    }
    /// Whether objects of this type record where they sit when a reference to them is made: the program uses addresses
    /// of it (refaddr.rs `Plan::addressed`, docs/STORED.md)
    pub fn addressed(&self, t: Ty<'tcx>) -> bool { self.cx.addressed(t) }
    /// A pointer to the place. mode: 0 `&`, 1 `&mut`, 2 raw.
    pub fn address(&self, p: &Place<'tcx>, target: Ty<'tcx>) -> R<E> {
        let cx = self.cx;
        let pl = self.place(p)?;
        let tk = cx.kind(target);
        let raw = matches!(tk, Kind::Raw(_));
        if let Some((ProjectionElem::Deref, rest)) = p.projection.split_last() {
            let src = self.place_n(p.local, rest)?;
            return Ok(match (cx.kind(src.ty), &tk) {
                (_, Kind::Void) => E::Undef,
                (Kind::Void, _) => E::New("ZstAddr".into(), vec![num(cx.layout(pl.ty).align.bytes() as u32)]),
                (_, Kind::Slice(_) | Kind::Dyn) => src.e,
                (Kind::RefVal(_), Kind::RefVal(_)) => src.e,
                (Kind::RefVal(_), _) => match self.addr_of.get(&p.local) { Some(&side) if rest.is_empty() => E::Var(side), _ => E::New("Copied".into(), vec![src.e]) },
                (_, Kind::RefVal(_)) => pl.e,
                // a reference to an object that keeps its pointer beside it (refaddr.rs `refobj`), made a raw pointer
                (Kind::Ref(_), Kind::Raw(i)) if rest.is_empty() && self.addr_of.contains_key(&p.local) => { cx.flag_raw(*i); E::Var(self.addr_of[&p.local]) }
                // (a reference to an object of an addressed type made from an element pointer, `&*p`: where it sits is
                // recorded, as it may be stored and its address asked later, docs/STORED.md. Not when the pointer is
                // read as the object itself: an object's own pointer, never an element's)
                (k, Kind::Ref(i)) if (matches!(k, Kind::Raw(_)) || matches!(cx.kind(cx.peel(src.ty)), Kind::Raw(_))) && cx.ind(*i) && !cx.is_slot(*i) && self.addressed(*i) && matches!(target.kind(), ty::Ref(_, _, m) if !m.is_mut()) => if pl.e == src.e { pl.e } else { call("$slotted", vec![src.e, pl.e]) },
                (_, Kind::Ref(i)) => if cx.ind(*i) && !cx.is_slot(*i) { pl.e } else { src.e },
                (_, Kind::Raw(i)) => { cx.flag_raw(*i); src.e }
                (a, k) => return Err(format!("reborrow {a:?} as {k:?}")),
            });
        }
        let e = match tk {
            Kind::Void => E::Undef,
            Kind::RefVal(_) => pl.e,
            Kind::Slice(_) | Kind::Dyn => pl.e,
            // a slot (a union kept as its field, like MaybeUninit) may hold nothing yet: a pointer to it names the place
            Kind::Ref(i) if cx.ind(i) => if cx.is_slot(i) && matches!(pl.e, E::Idx(..) | E::Mem(..)) { E::Ref(b(pl.e)) } else if let (E::Idx(a, k), true) = (&pl.e, self.addressed(i) && matches!(target.kind(), ty::Ref(_, _, m) if !m.is_mut())) {
                // (an element of an addressed type, `&ps[2]`: where it sits is recorded, docs/STORED.md)
                call("$slot", vec![(**a).clone(), (**k).clone()])
            } else if let (E::Mem(o, k), true, Some((ProjectionElem::Field(fi, _), before))) = (&pl.e, self.addressed(i) && matches!(target.kind(), ty::Ref(_, _, m) if !m.is_mut()), p.projection.split_last()) {
                // (a field of a struct: its owner and offset, so its address is the owner's plus that)
                let owner = Place::ty_from(p.local, before, &self.body.local_decls, cx.tcx).ty;
                if matches!(cx.kind(cx.peel(owner)), Kind::Struct) && !matches!(before.last(), Some(ProjectionElem::Downcast(..))) && cx.sized(owner) {
                    let l = cx.layout(owner);
                    call("$slotIn", vec![(**o).clone(), E::Str(k.clone()), num(l.fields.offset(fi.as_usize()).bytes() as u32), num(l.size.bytes() as u32)])
                } else { pl.e }
            } else { pl.e },
            Kind::Raw(_) if cx.void(pl.ty) => E::New("ZstAddr".into(), vec![num(cx.layout(pl.ty).align.bytes() as u32)]),
            Kind::Raw(i) if cx.ind(i) => { cx.flag_raw(i); if matches!(pl.e, E::Idx(..)) || cx.is_slot(i) && matches!(pl.e, E::Mem(..)) { E::Ref(b(pl.e)) } else { pl.e } }
            Kind::Ref(_) | Kind::Raw(_) => match pl.e {
                E::Mem(..) | E::Idx(..) => E::Ref(b(pl.e)),
                // (into a value reached through a reference that is the value, `&(*o).0` of an `&Option<u8>`: a pointer
                // to a copy, whose address can't be compared, rt.js `$peq`)
                e if p.projection.iter().enumerate().any(|(j, x)| matches!(x, ProjectionElem::Deref) && matches!(cx.kind(Place::ty_from(p.local, &p.projection[..j], &self.body.local_decls, cx.tcx).ty), Kind::RefVal(_))) => E::New("Copied".into(), vec![e]),
                e => E::New("Cell".into(), vec![e]),
            },
            k => return Err(format!("address of {} as {k:?}", pl.ty)),
        };
        // (a pointer: a reference kept as its value, a number, has no address to give)
        if matches!(tk, Kind::Ref(_) | Kind::Raw(_)) { self.arr_field(p, e) } else { Ok(e) }
    }
    /// A pointer to an array that is a field of an object, or to one of its elements, in a program that uses addresses
    /// (refaddr.rs `Plan::addrs`): an array is its own pointer, so the runtime is told where it sits, its owner's
    /// pointer and the field's offset (rt.js `$inField`), and its address is the owner's plus that offset
    fn arr_field(&self, p: &Place<'tcx>, e: E) -> R<E> {
        let cx = self.cx;
        if !cx.ref_plan.as_ref().is_some_and(|pl| pl.addrs) { return Ok(e) }
        let pr = &p.projection;
        // (the array place: the place itself when it is an array, else the one its last index is into)
        let own_arr = matches!(cx.kind(cx.peel(p.ty(&self.body.local_decls, cx.tcx).ty)), Kind::Arr(..));
        let k = match pr.last() { Some(ProjectionElem::Index(_) | ProjectionElem::ConstantIndex { .. }) if !own_arr => pr.len() - 1, _ => pr.len() };
        // a row of an array of arrays (`&m[1]`, `&m[1][2]`): it sits in its outer array, at the row's element there
        if let Some(ProjectionElem::Index(_) | ProjectionElem::ConstantIndex { .. }) = k.checked_sub(1).map(|j| pr[j]) {
            let row = Place { local: p.local, projection: cx.tcx.mk_place_elems(&pr[..k]) };
            let rt = row.ty(&self.body.local_decls, cx.tcx).ty;
            if !matches!(cx.kind(cx.peel(rt)), Kind::Arr(..)) { return Ok(e) }
            let at = self.place(&row)?.e;
            if !matches!(at, E::Idx(..)) { return Ok(e) }
            return Ok(call("$inField", vec![e, E::Ref(b(at)), num(0), num(cx.layout(rt).size.bytes() as u32)]));
        }
        let Some(ProjectionElem::Field(i, t)) = k.checked_sub(1).map(|j| pr[j]) else { return Ok(e) };
        if !matches!(cx.kind(t), Kind::Arr(..)) { return Ok(e) }
        let (variant, n) = match k.checked_sub(2).map(|j| pr[j]) { Some(ProjectionElem::Downcast(_, v)) => (Some(v), k - 2), _ => (None, k - 1) };
        let prefix = Place { local: p.local, projection: cx.tcx.mk_place_elems(&pr[..n]) };
        let owner = prefix.ty(&self.body.local_decls, cx.tcx).ty;
        if !cx.sized(owner) || cx.is_slot(owner) || !cx.ind(owner) { return Ok(e) }
        // (a property of the owner's object, not the owner itself, a newtype kept as its array, or a view onto it)
        if !matches!(self.field(&Pl { e: E::Undef, ty: owner, variant }, i, t)?, E::Mem(o, _) if *o == E::Undef) { return Ok(e) }
        let lay = match variant { Some(v) => cx.for_variant(owner, v), None => cx.layout(owner) };
        let off = lay.fields.offset(i.as_usize()).bytes() as u32;
        let size = cx.layout(owner).size.bytes() as u32;
        // (the owner's pointer as a reference to it whose address is used has it: through a pointer kept beside a
        // reference, a field a `SubField` of its own owner's)
        let o = self.side_ptr(&prefix, owner)?;
        Ok(call("$inField", vec![e, o, num(off), num(size)]))
    }
    /// Reads a place as a value that the program now owns.
    fn read(&self, p: &Place<'tcx>, is_move: bool) -> R<E> {
        let cx = self.cx;
        if let Some((x, y)) = self.split.get(&p.local) { if p.projection.is_empty() { return Ok(E::Arr(vec![E::Var(*x), E::Var(*y)])) } }
        let pl = self.place(p)?;
        if cx.sized(pl.ty) && cx.void(pl.ty) { return Ok(E::Undef) }
        if !cx.needs_clone(pl.ty) { return Ok(pl.e) }
        // MIR may copy a value whose type is not Copy: either a move in disguise, or a real duplicate (an inlined clone).
        // Only a local that is dead afterwards (never borrowed) is certainly a move, whole or a field of it (the Err
        // that `?` passes on: `copy ((_3 as Err).0)`)
        if !is_move && p.projection.iter().all(|e| matches!(e, ProjectionElem::Field(..) | ProjectionElem::Downcast(..))) && self.dead_after.contains(&(self.at, p.local)) { return Ok(pl.e) }
        let through_raw = matches!(p.projection.split_last(), Some((ProjectionElem::Deref, rest)) if matches!(self.place_n(p.local, rest).map(|s| cx.kind(s.ty)), Ok(Kind::Raw(_))));
        if !is_move && (cx.copyable(pl.ty) || !through_raw) { return Ok(cx.clone_e(pl.ty, pl.e)) }
        // reading through a raw pointer duplicates the value; the original object may be written in place afterwards
        if let Some((ProjectionElem::Deref, rest)) = p.projection.split_last() {
            let src = self.place_n(p.local, rest)?;
            let direct = !cx.ind(pl.ty);
            if !direct && !src.ty.is_box() && !(rest.is_empty() && self.bare.contains(&p.local) && is_move) && !is_move {
                return Ok(if let Kind::Raw(_) = cx.kind(src.ty) { if rest.is_empty() && self.bare.contains(&p.local) { cx.clone_e(pl.ty, src.e) } else { cx.flag_raw(pl.ty); cx.clone_e(pl.ty, call("$readRaw", vec![src.e])) } } else { cx.clone_e(pl.ty, pl.e) });
            }
        }
        Ok(pl.e)
    }
    pub fn op(&self, o: &Operand<'tcx>) -> R<E> {
        match o {
            Operand::Copy(p) => self.read(p, false),
            Operand::Move(p) => self.read(p, true),
            Operand::Constant(c) => {
                let t = c.const_.ty();
                if self.cx.sized(t) && self.cx.void(t) { return Ok(E::Undef) }
                let v = c.const_.eval(self.cx.tcx, self.cx.env, c.span).map_err(|_| "constant evaluation".to_string())?;
                // a shared TypeId (`TypeId::of::<T>()`): one module constant per type, as intrinsics.rs `type_id_eq` hoists
                // its literal operands, under the same key; equal TypeIds are then mostly the same array, which `$tidEq`
                // checks first
                if self.cx.share_type_ids && self.cx.is_type_id(t) { let lit = self.cx.const_value(v, t)?; return Ok(glob(&self.cx.hoist(&format!("tid {lit:?}"), "TYPEID", lit))) }
                // a constant table of numbers (memchr's byte ranks) is made once, not on every use; each use gets a copy,
                // which `array_copies` drops when the copy is only read
                if let Kind::Arr(el, n) = self.cx.kind(t) { if n >= 16 && self.cx.storage(el) != "Array" {
                    let key = format!("lit {v:?} {t}");
                    let have = self.cx.hoisted.borrow().get(&key).cloned();
                    let g = match have { Some(g) => g, None => { let lit = self.cx.const_value(v, t)?; self.cx.hoist(&key, "LIT", lit) } };
                    return Ok(mcall(glob(&g), "slice", vec![]));
                } }
                self.cx.const_value(v, t)
            }
            Operand::RuntimeChecks(r) => Ok(E::Bool(r.value(self.cx.tcx.sess))),
        }
    }
    pub fn op_ty(&self, o: &Operand<'tcx>) -> Ty<'tcx> { o.ty(&self.body.local_decls, self.cx.tcx) }
    pub fn k(&self, t: Ty<'tcx>) -> Kind<'tcx> { self.cx.kind(self.cx.peel(t)) }

    pub fn store(&mut self, p: &Place<'tcx>, v: E) -> R<()> {
        let cx = self.cx;
        if let Some((x, y)) = self.split.get(&p.local).copied() {
            if p.projection.is_empty() { if let E::Arr(a) | E::New(_, a) = v { self.cur.push(S::Assign(E::Var(x), a[0].clone())); self.cur.push(S::Assign(E::Var(y), a[1].clone())); return Ok(()) } return Err("split store".into()) }
        }
        let pl = self.place(p)?;
        if cx.sized(pl.ty) && cx.void(pl.ty) { if fx(&v).writes { self.cur.push(S::Expr(v)) } return Ok(()) }
        if cx.ind(pl.ty) {
            // fields of one-field wrappers cost nothing (`(*a).0` is `*a`), so look past them for the deref
            let mut proj: &[PlaceElem<'tcx>] = &p.projection[..];
            while let Some((ProjectionElem::Field(..), before)) = proj.split_last() {
                match self.place_n(p.local, before) { Ok(q) if matches!(cx.kind(q.ty), Kind::New(..)) => proj = before, _ => break }
            }
            if let Some((ProjectionElem::Deref, rest)) = proj.split_last() {
                let src = self.place_n(p.local, rest)?;
                // (through a raw pointer to a local, whose place is the local's own variable (`base.write(v)` with
                // `base = &raw mut v`): in place too, as pointers into its fields must see the write)
                let whole_local = matches!(cx.kind(src.ty), Kind::Raw(_)) && matches!(pl.e, E::Var(_)) && !cx.is_slot(pl.ty);
                if matches!(cx.kind(src.ty), Kind::Ref(_)) && !cx.is_slot(pl.ty) || matches!(cx.kind(cx.peel(pl.ty)), Kind::Arr(..)) || (rest.is_empty() && self.bare.contains(&p.local)) || whole_local {
                    cx.flag_set(pl.ty);
                    let s = match cx.kind(cx.peel(pl.ty)) { Kind::Arr(..) => S::Expr(call("$setArr", vec![unarr(pl.e), v])), _ => S::Expr(mcall(pl.e, "$set", vec![v])) };
                    self.cur.push(s);
                    return Ok(());
                }
                // (a struct with an array field, written whole through a raw pointer, an array's element: in place when a
                // pointer into one of its array fields was made, rt.js `$inPlaceRaw`, as that pointer is the array and
                // must see the write; only where the program uses addresses)
                if matches!(cx.kind(src.ty), Kind::Raw(_)) && cx.ref_plan.as_ref().is_some_and(|pl| pl.addrs) && matches!(cx.kind(cx.peel(pl.ty)), Kind::Struct) && !cx.is_slot(pl.ty) && self.has_arr_field(pl.ty, 0) {
                    cx.flag_set(pl.ty);
                    self.cur.push(S::Expr(call("$inPlaceRaw", vec![src.e, v])));
                    return Ok(());
                }
            }
        }
        if pl.e == v { return Ok(()) }
        // (a whole aggregate local that a raw pointer may point into: written in place once it has its object)
        if p.projection.is_empty() && self.inplace.contains(&p.local) && matches!(pl.e, E::Var(_)) {
            let f = match cx.kind(cx.peel(pl.ty)) { Kind::Arr(..) => "$inPlaceArr", _ => { cx.flag_set(pl.ty); "$inPlace" } };
            self.cur.push(S::Assign(pl.e.clone(), call(f, vec![pl.e, v])));
            return Ok(());
        }
        // (a place that is a call or a new view, a byte union's array field `new Float64Array(w.buffer, ..)`: written in place)
        if matches!(pl.e, E::Call(..) | E::New(..)) { self.cur.push(S::Expr(call("$setArr", vec![unarr(pl.e), v]))); return Ok(()) }
        self.cur.push(S::Assign(pl.e, v));
        Ok(())
    }

    // ---------------- arithmetic
    pub fn arith(&self, op: BinOp, x: E, y: E, t: Ty<'tcx>, yt: Ty<'tcx>) -> R<E> {
        use BinOp::*;
        let k = self.k(t);
        let cmp = |o: BinOp| match o { Eq => "===", Ne => "!==", Lt => "<", Le => "<=", Gt => ">", _ => ">=" };
        Ok(match (&k, op) {
            (Kind::Raw(_) | Kind::Ref(_), Eq) => call("$peq", vec![x, y]),
            (Kind::Raw(_) | Kind::Ref(_), Ne) => not(call("$peq", vec![x, y])),
            (Kind::Raw(i) | Kind::Ref(i), Lt | Le | Gt | Ge) => bin(cmp(op), call("$pcmp", self.cx.addr_args(vec![x, y], *i)), num(0)),
            (Kind::Raw(i), Offset) => { let _ = yt; let n = self.cx.layout(*i).size.bytes() as u32; call("$padd", if n == 1 { vec![x, y] } else { vec![x, y, num(n)] }) }
            (Kind::Slice(_) | Kind::Dyn, Eq) => call("$feq", vec![x, y]),
            (Kind::Slice(_) | Kind::Dyn, Ne) => not(call("$feq", vec![x, y])),
            (Kind::Void, Eq | Le | Ge) => E::Bool(true),
            (Kind::Void, _) => E::Bool(false),
            (Kind::Num(_, _, true), Lt | Le | Gt | Ge) => bin(match op { Lt => "<f", Le => "<=f", Gt => ">f", _ => ">=f" }, x, y),
            (_, Eq | Ne | Lt | Le | Gt | Ge) => bin(cmp(op), x, y),
            (_, Cmp) => call("$cmp", vec![x, y]),
            (Kind::Bool, BitAnd) => bin("&&", x, y), // operands are already values
            (Kind::Bool, BitOr) => bin("||", x, y),
            (Kind::Bool, BitXor) => bin("!==", x, y),
            (Kind::Num(_, _, true), _) => { let o = match op { Add => "+", Sub => "-", Mul => "*", Div => "/", Rem => "%", _ => return Err(format!("{op:?} on {t}")) }; wrap(bin(o, x, y), &k) }
            (Kind::Num(bits, signed, _), _) => match op {
                AddUnchecked | SubUnchecked if *bits == 32 && !signed => bin(if op == AddUnchecked { "+" } else { "-" }, x, y),
                Add | AddUnchecked => wrap(bin("+", x, y), &k),
                Sub | SubUnchecked => wrap(bin("-", x, y), &k),
                Mul | MulUnchecked => if *bits == 32 { let m = call("Math.imul", vec![x, y]); if *signed { m } else { wrap(m, &k) } } else { wrap(bin("*", x, y), &k) },
                Div => wrap(bin("/", x, y), &if *signed { if *bits == 32 { Kind::Num(32, true, false) } else { k.clone() } } else { Kind::Num(32, false, false) }),
                Rem => if *signed { bin("|", bin("%", x, y), num(0)) } else { bin("%", x, y) },
                BitAnd => self.bits("&", x, y, *bits, *signed), BitOr => self.bits("|", x, y, *bits, *signed), BitXor => self.bits("^", x, y, *bits, *signed),
                Shl | ShlUnchecked => { let y = self.shift_amount(y, yt, *bits); wrap(bin("<<", x, y), &k) }
                Shr | ShrUnchecked => { let y = self.shift_amount(y, yt, *bits); if *signed { bin(">>", x, y) } else { bin(">>>", x, y) } }
                _ => return Err(format!("{op:?}")),
            },
            (Kind::Big(bits, signed), _) => {
                let sh = |y: E| { let y = if matches!(self.k(yt), Kind::Big(..)) { y } else { call("BigInt", vec![y]) }; bin("&", y, E::Big((bits - 1).to_string())) };
                match op {
                    Add | AddUnchecked => wrap(bin("+", x, y), &k), Sub | SubUnchecked => wrap(bin("-", x, y), &k), Mul | MulUnchecked => wrap(bin("*", x, y), &k),
                    Div => if *signed { wrap(bin("/", x, y), &k) } else { bin("/", x, y) }, Rem => bin("%", x, y),
                    BitAnd => bin("&", x, y), BitOr => bin("|", x, y), BitXor => bin("^", x, y),
                    Shl | ShlUnchecked => wrap(bin("<<", x, sh(y)), &k), Shr | ShrUnchecked => bin(">>", x, sh(y)),
                    _ => return Err(format!("{op:?}")),
                }
            }
            (k, op) => return Err(format!("{op:?} on {t} ({k:?})")),
        })
    }
    fn shift_amount(&self, y: E, yt: Ty<'tcx>, bits: u8) -> E {
        let y = if matches!(self.k(yt), Kind::Big(..)) { call("Number", vec![y]) } else { y };
        if bits == 32 || matches!(y, E::Num(n) if n >= 0.0 && n < bits as f64) { y } else { bin("&", y, num(bits - 1)) }
    }
    fn bits(&self, op: &'static str, x: E, y: E, bits: u8, signed: bool) -> E { let e = bin(op, x, y); if bits == 32 && !signed { if is_u32(&e) { e } else { bin(">>>", e, num(0)) } } else { e } }

    pub fn checked(&mut self, op: BinOp, x: E, y: E, t: Ty<'tcx>) -> R<(E, E)> {
        let k = self.k(t);
        let o = match op { BinOp::AddWithOverflow => "+", BinOp::SubWithOverflow => "-", _ => "*" };
        // the exact result, then its wrapped form
        let exact = match &k {
            Kind::Num(32, ..) if o == "*" => call("$mulx", vec![x, y]),
            _ => bin(o, x, y),
        };
        let v = self.tmp();
        self.cur.push(S::Assign(E::Var(v), exact));
        let w = match &k { Kind::Num(32, s, _) if o == "*" => call(if *s { "$toI32" } else { "$toU32" }, vec![E::Var(v)]), _ => wrap(E::Var(v), &k) };
        let w = if matches!(k, Kind::Big(..)) { w } else { w };
        Ok((w.clone(), bin("!==", w, E::Var(v))))
    }

    pub fn int_cast(&self, e: E, from: &Kind<'tcx>, to: &Kind<'tcx>) -> R<E> {
        Ok(match (from, to) {
            (a, c) if a == c => e,
            (Kind::Bool, Kind::Num(..)) => E::Cond(b(e), b(num(1)), b(num(0))),
            (Kind::Bool, Kind::Big(..)) => E::Cond(b(e), b(E::Big("1".into())), b(E::Big("0".into()))),
            (Kind::Num(8, false, _), Kind::Bool) => bin("!==", e, num(0)),
            (Kind::Num(f, fs, _), Kind::Num(n, ns, _)) => if (n > f && (*ns == *fs || (*ns && !*fs))) || (n == f && fs == ns) { e } else { wrap(e, to) },
            (Kind::Num(_, fs, _), Kind::Big(_, ns)) => { let x = call("BigInt", vec![e]); if *fs && !*ns { wrap(x, to) } else { x } }
            (Kind::Big(..), Kind::Num(n, s, _)) => call("Number", vec![call(if *s { "BigInt.asIntN" } else { "BigInt.asUintN" }, vec![num(*n), e])]),
            (Kind::Big(f, fs), Kind::Big(n, ns)) => if n > f && (fs == ns || *ns) { e } else { wrap(e, to) },
            (a, c) => return Err(format!("integer cast {a:?} to {c:?}")),
        })
    }
    /// Descriptor of how a number type is stored, for pointer casts that change the element type.
    fn desc(&self, t: Ty<'tcx>) -> E { glob(&format!("$D.{}", match self.cx.storage(t) { "Array" => match self.k(t) { Kind::Bool => "bool".into(), Kind::Raw(_) | Kind::Ref(_) if self.cx.layout(t).size.bytes() == 4 => "ptr".into(), _ => format!("obj{}", "") }, s => s.to_string() })) }
    /// a thin pointer, whose byte form is its address
    fn thin_ptr(&self, t: Ty<'tcx>) -> bool { matches!(self.k(t), Kind::Raw(_) | Kind::Ref(_)) && self.cx.layout(t).size.bytes() == 4 }
    /// A cast between raw pointers; `from` and `to` are the pointer types, `a` and `c` what they point to.
    fn raw_cast(&self, e: E, from: Ty<'tcx>, to: Ty<'tcx>, a: Ty<'tcx>, c: Ty<'tcx>) -> E {
        let ro = |t: Ty<'tcx>| matches!(t.kind(), ty::RawPtr(_, m) | ty::Ref(_, _, m) if !m.is_mut());
        let _g = RoGuard::set(ro(from) || ro(to));
        self.ptr_cast(e, a, c)
    }
    pub fn ptr_cast(&self, e: E, from: Ty<'tcx>, to: Ty<'tcx>) -> E {
        let cx = self.cx;
        if from == to || cx.peel(from) == cx.peel(to) { return e }
        let (sf, st) = (cx.storage(from), cx.storage(to));
        // a struct and its first field
        // a struct pointer cast to a byte pointer means its bytes, even when the first field is a byte
        let bytes = matches!(self.k(to), Kind::Num(8, ..)) && matches!(self.k(from), Kind::Struct) && self.byte_layout(from, 0).is_some();
        if let Some(n) = self.first_field(from, to).filter(|_| !bytes) { return call(if cx.ind(to) { "$first" } else { "$field" }, vec![e, E::Str(n)]) }
        // a pointer to a first field, back to its struct; or, when the pointer is into raw bytes (hashbrown's control bytes
        // cast to its bucket type), an ordinary cast of raw memory, decided when it runs
        if let Some(k) = self.first_field_depth(to, from, 0) {
            let mut a = vec![e, self.desc(to), num(cx.layout(to).size.bytes() as u32), self.desc(from)];
            if k > 1 { a.push(num(k as u32)) }
            return call("$container", a)
        }
        if cx.void(to) || !cx.sized(to) { return e }
        if sf == st && sf != "Array" { return e }
        // `slice::from_ref` of a plain value behind a shared pointer: an element keeps a view onto its array; a value
        // in a field or cell cannot be aliased, but nothing can change it while it is borrowed, so the array holds a copy
        if !cx.ind(from) && !cx.void(from) && matches!(self.k(to), Kind::Arr(a, 1) if cx.peel(a) == cx.peel(from)) {
            return call(if CAST_RO.with(|c| c.get()) { "$oneOf" } else { "$oneMut" }, vec![e, glob(cx.storage(from))]);
        }
        match (self.k(from), self.k(to)) {
            (Kind::Arr(a, _), Kind::Arr(..)) if cx.peel(a) == cx.peel(to) => return call("$arrPtr", vec![e]),
            // (an array of arrays as one array of their elements, `[[T; N]; M]` as `[T; N * M]`: a flat view of the rows)
            (Kind::Arr(a, n), Kind::Arr(c, m)) if matches!(self.k(a), Kind::Arr(x, k) if cx.peel(x) == cx.peel(c) && k * n == m) => return call("$flatRows", vec![e]),
            (Kind::Arr(a, n), Kind::Arr(c, m)) if matches!((self.k(a), self.k(c)), (Kind::Arr(x, k), Kind::Arr(y, j)) if cx.peel(x) == cx.peel(y) && k * n == j * m && k != j) => { let Kind::Arr(_, j) = self.k(c) else { unreachable!() }; return call("$reshape", vec![e, num(j as u32)]) }
            (Kind::Arr(a, n), Kind::Arr(c, m)) if cx.peel(a) == cx.peel(c) => return if n == m { e } else { call("$ptrArr", vec![call("$arrPtr", vec![e]), num(m as u32)]) },
            // an array of one number type as an array of another (`[u32; 64]` as `[u8; 256]`, rand_chacha's results):
            // a typed view of the same memory, so that writes through either reach the other
            (Kind::Arr(a, _), Kind::Arr(c, m)) if cx.storage(a) != "Array" && cx.storage(c) != "Array" && matches!(self.k(a), Kind::Num(..) | Kind::Big(..)) && matches!(self.k(c), Kind::Num(..) | Kind::Big(..)) => {
                let v = call("$pcast", vec![call("$arrPtr", vec![e]), glob(&format!("$D.{}", cx.storage(c))), num(cx.layout(c).size.bytes() as u32), glob(&format!("$D.{}", cx.storage(a)))]);
                return call("$ptrArr", vec![v, num(m as u32)]);
            }
            (Kind::Arr(a, _), x) if !matches!(x, Kind::Arr(..)) => return self.ptr_cast(call("$arrPtr", vec![e]), a, to),
            (_, Kind::Arr(a, n)) if cx.storage(a) == sf && sf != "Array" => return call("$ptrArr", vec![e, num(n as u32)]),
            // elements kept in a plain JS array (bool, u128, objects): the same view, read-only unless it is all of it
            (_, Kind::Arr(a, n)) if cx.peel(a) == cx.peel(from) && sf == "Array" && !(cx.ind(a) && n == 1) => return call("$ptrArr", vec![e, num(n as u32), E::Bool(CAST_RO.with(|c| c.get()))]),
            // bytes (or other numbers) seen as an array of a different number type: a typed view, then the array
            (Kind::Num(..) | Kind::Big(..), Kind::Arr(a, n)) if sf != "Array" && cx.storage(a) != "Array" && matches!(self.k(a), Kind::Num(..) | Kind::Big(..)) => {
                let v = call("$pcast", vec![e, glob(&format!("$D.{}", cx.storage(a))), num(cx.layout(a).size.bytes() as u32), glob(&format!("$D.{sf}"))]);
                return call("$ptrArr", vec![v, num(n as u32)]);
            }
            _ => {}
        }
        let ro = CAST_RO.with(|c| c.get());
        // a shared pointer to one object as a pointer to an array of one (`slice::from_ref`): the array holds the object itself
        if ro && cx.ind(from) && matches!(self.k(to), Kind::Arr(a, 1) if cx.peel(a) == cx.peel(from)) { return call("$one", vec![e]) }
        // (a mutable one, `slice::from_mut`: the array's element is the place, read and written through the pointer,
        // so a whole write reaches the object, `$set`)
        if !ro && cx.ind(from) && !cx.is_slot(from) && matches!(self.k(to), Kind::Arr(a, 1) if cx.peel(a) == cx.peel(from)) { cx.flag_set(from); return call("$oneMut", vec![e, glob("Array")]) }
        // the bytes of a plain struct: reads see its current fields, writes go back into them
        if matches!(self.k(from), Kind::Struct) && (matches!(self.k(to), Kind::Num(..) | Kind::Big(..)) || matches!(self.k(to), Kind::Arr(a, _) if matches!(self.k(a), Kind::Num(8, ..)))) {
            if let Some(l) = self.byte_layout(from, 0) {
                let v = call("$bytesOf", vec![e.clone(), l, E::Bool(ro)]);
                return match self.k(to) {
                    Kind::Arr(_, n) => call("$ptrArr", vec![v, num(n as u32)]),
                    Kind::Num(8, ..) => v,
                    _ => call("$pcast", vec![v, glob(&format!("$D.{}", cx.storage(to))), num(cx.layout(to).size.bytes() as u32), glob("$D.Uint8Array")]),
                };
            }
        }
        // shared bytes seen as plain structs (`align_to::<(usize, usize)>()`): each read decodes one from the bytes
        if ro && matches!(self.k(from), Kind::Num(8, ..)) && matches!(self.k(to), Kind::Struct) {
            if let Some(l) = self.byte_layout(to, 0) { return call("$pcast", vec![e, l, num(cx.layout(to).size.bytes() as u32), glob(&format!("$D.{sf}"))]) }
        }
        // reading one aggregate type as a different one is not supported: refuse when it is used
        let adt = |t: Ty<'tcx>| t.ty_adt_def().map(|a| a.did());
        match (self.k(from), self.k(to)) {
            // (both plain, so a Vec's buffer reused as another element type, `Vec::from_raw_parts`, can carry its
            // elements over through their bytes, rt.js `$vecFrom`)
            (Kind::Struct, Kind::Arr(..)) | (Kind::Struct, Kind::Struct) if adt(cx.peel(from)) != adt(cx.peel(to)) || !matches!(self.k(to), Kind::Struct) => {
                return match (self.elem_layout(from), self.elem_layout(to)) { (Some(a), Some(b)) => call("$pun", vec![e, a, b]), _ => call("$pun", vec![e]) }
            }
            (Kind::Struct, Kind::Arr(..)) | (Kind::Arr(..), Kind::Struct) | (Kind::Struct, Kind::EnumClass) | (Kind::EnumClass, Kind::Struct) => return call("$pun", vec![e]),
            (Kind::Struct, Kind::Struct) if adt(cx.peel(from)) != adt(cx.peel(to)) => return call("$pun", vec![e]),
            (Kind::Struct | Kind::EnumClass, Kind::Num(..) | Kind::Big(..)) | (Kind::Num(..) | Kind::Big(..), Kind::Struct | Kind::EnumClass) if !matches!(self.k(from), Kind::Num(8, ..)) => {
                // a struct pointer as bytes is usually moved to one of its fields (Arc's `data_ptr`)
                if matches!(self.k(from), Kind::Struct) { cx.flag(cx.peel(from), |c| c.offs = true) }
                // (and as bytes to copy, the struct's size: rt.js ByteOf)
                if matches!(self.k(from), Kind::Struct) && matches!(self.k(to), Kind::Num(8, ..)) { return call("$pun", vec![e, E::Undef, E::Undef, num(cx.layout(from).size.bytes() as u32)]) }
                return call("$pun", vec![e]);
            }
            _ => {}
        }
        // a struct in raw memory may be written one field at a time before it exists: the cast carries its class
        let class = |a: &mut Vec<E>| if matches!(self.k(to), Kind::Struct) && st == "Array" && cx.peel(to).ty_adt_def().is_some_and(|a| a.is_struct()) { if a.len() == 3 { a.push(E::Undef) } cx.flag(cx.peel(to), |c| c.blank = true); a.push(glob(&cx.class(cx.peel(to)))) };
        if st == "Array" && sf == "Array" && !matches!(self.k(to), Kind::Bool) && !matches!(self.k(from), Kind::Bool) && !self.thin_ptr(from) && !self.thin_ptr(to) { let mut a = vec![e, glob("$D.obj"), num(cx.layout(to).size.bytes() as u32)]; class(&mut a); return call("$pcast", a) }
        let mut a = vec![e, self.desc(to), num(cx.layout(to).size.bytes() as u32)];
        if sf != "Array" || self.thin_ptr(from) { a.push(self.desc(from)) }
        class(&mut a);
        call("$pcast", a)
    }

    fn first_field(&self, outer: Ty<'tcx>, inner: Ty<'tcx>) -> Option<String> {
        let cx = self.cx;
        if !cx.sized(outer) || !cx.sized(inner) || !matches!(cx.kind(outer), Kind::Struct) || cx.void(inner) { return None }
        let l = cx.layout(outer);
        cx.fields(outer, FIRST_VARIANT).into_iter().enumerate().find(|(i, f)| !cx.void(f.1) && l.fields.offset(*i).bytes() == 0 && cx.peel(f.1) == cx.peel(inner)).map(|x| x.1.0)
    }
    /// How many structs up `outer` is from `inner` through fields at offset 0 (`container_of` two levels up with both
    /// offsets 0: the pointer to `(*s).inner.c` is a pointer to `s`)
    fn first_field_depth(&self, outer: Ty<'tcx>, inner: Ty<'tcx>, depth: u32) -> Option<u32> {
        if depth > 4 { return None }
        if self.first_field(outer, inner).is_some() { return Some(1) }
        let cx = self.cx;
        if !cx.sized(outer) || !matches!(cx.kind(outer), Kind::Struct) { return None }
        let l = cx.layout(outer);
        let first = cx.fields(outer, FIRST_VARIANT).into_iter().enumerate().find(|(i, f)| !cx.void(f.1) && l.fields.offset(*i).bytes() == 0).map(|x| x.1 .1)?;
        if matches!(cx.kind(cx.peel(first)), Kind::Struct) { self.first_field_depth(first, inner, depth + 1).map(|k| k + 1) } else { None }
    }
    /// A trait object pointer as another (a cast or transmute keeps data pointer and vtable): to `dyn Fn`/`dyn FnMut`
    /// from anything else, the function calling its slot
    fn dyn_cast(&self, e: E, from: Ty<'tcx>, to: Ty<'tcx>) -> E {
        match (self.cx.fn_dyn(from), self.cx.fn_dyn(to)) { (a, Some(m)) if a != Some(m) => call("$asFn", vec![e, num(m)]), _ => e }
    }
    pub fn transmute(&self, e: E, from: Ty<'tcx>, to: Ty<'tcx>) -> R<E> {
        let cx = self.cx;
        // between pointers or references, a shared side makes the cast read-only (see CAST_RO)
        let shared = |t: Ty<'tcx>| matches!(t.kind(), ty::RawPtr(_, m) | ty::Ref(_, _, m) if !m.is_mut());
        let ptr = |t: Ty<'tcx>| matches!(t.kind(), ty::RawPtr(..) | ty::Ref(..));
        let _ro = (ptr(from) && ptr(to)).then(|| RoGuard::set(shared(from) || shared(to)));
        let (from, to) = (cx.peel(from), cx.peel(to));
        let (f, t) = (cx.kind(from), cx.kind(to));
        if (&f, &t) == (&Kind::Dyn, &Kind::Dyn) { return Ok(self.dyn_cast(e, from, to)) }
        if from == to || f == t && !matches!(f, Kind::Raw(_) | Kind::Slice(_) | Kind::Struct | Kind::EnumClass | Kind::EnumNum) { return Ok(e) }
        Ok(match (&f, &t) {
            (_, Kind::Void) => e,
            // a value with no bytes becoming a pointer to a zero-sized array (`Box<MaybeUninit<[(); N]>>` to `Box<[(); N]>`):
            // a pointer to an array is the array, so an empty one
            (Kind::Void, Kind::Ref(p) | Kind::Raw(p)) if cx.layout(*p).size.bytes() == 0 && matches!(cx.kind(cx.peel(*p)), Kind::Arr(..)) => cx.blank(*p),
            (Kind::Raw(a), Kind::Raw(c)) => self.raw_cast(e, from, to, *a, *c),
            (Kind::RefVal(a), Kind::Raw(c)) => { let p = E::New("Copied".into(), vec![e]); if cx.peel(*a) == cx.peel(*c) { p } else { self.ptr_cast(p, *a, *c) } }
            (Kind::Ref(a), Kind::Raw(c)) => { cx.flag_raw(*a); self.raw_cast(e, from, to, *a, *c) }
            (Kind::Raw(a), Kind::RefVal(c)) => deref(self.ptr_cast(e, *a, *c)),
            (Kind::Raw(a), Kind::Ref(c)) => { let p = self.ptr_cast(e, *a, *c); if matches!(self.k(*c), Kind::Arr(..)) { call("$arr", vec![p]) } else if cx.ind(*c) && !cx.is_slot(*c) { cx.flag_raw(*c); deref(p) } else { p } }
            (Kind::Ref(a), Kind::Ref(c)) => self.ptr_cast(e, *a, *c),
            (Kind::Ref(a), Kind::RefVal(c)) => deref(self.ptr_cast(e, *a, *c)),
            // the place of a zero-sized value is not kept: a made-up address, which refuses to become a number
            (Kind::Void, Kind::Raw(c)) => E::New("ZstAddr".into(), vec![num(cx.layout(*c).align.bytes() as u32)]),
            // nothing as an array with no bytes (`MaybeUninit<[T; 0]>::assume_init`, slab's `get_disjoint_mut::<0>`): empty
            (Kind::Void, Kind::Arr(..)) if cx.layout(to).size.bytes() == 0 => cx.blank(to),
            (Kind::Slice(_), Kind::Raw(c)) | (Kind::Slice(_), Kind::Ref(c)) if !cx.sized(*c) => call("$owner", vec![e]),
            (Kind::Arr(a, n), Kind::Struct) if cx.layout(*a).size.bytes() == 1 && cx.layout(to).size.bytes() == *n => self.struct_from_bytes(e, to)?,
            (Kind::Struct, Kind::Arr(a, n)) if cx.layout(*a).size.bytes() == 1 && cx.layout(from).size.bytes() == *n => self.struct_to_bytes(e, from)?,
            // a struct and a number of the same size meet in bytes
            (Kind::Struct, Kind::Num(..) | Kind::Big(..)) | (Kind::Num(..) | Kind::Big(..), Kind::Struct) if cx.layout(from).size == cx.layout(to).size => {
                let bytes = Ty::new_array(cx.tcx, cx.tcx.types.u8, cx.layout(from).size.bytes());
                if matches!(f, Kind::Struct) { self.transmute(self.struct_to_bytes(e, from)?, bytes, to)? } else { self.struct_from_bytes(self.transmute(e, from, bytes)?, to)? }
            }
            (Kind::Slice(a), Kind::Slice(c)) => if cx.storage(*a) == cx.storage(*c) { e } else { return Err(format!("transmute {from} to {to}")) },
            (Kind::Dyn, Kind::Dyn) | (Kind::Fn, Kind::Fn) | (Kind::Fn, Kind::Raw(_)) => e,
            // a function pointer kept as an address or an integer (futures 0.1, callback tables): the function at it
            (Kind::Raw(_), Kind::Fn) | (Kind::Num(32, false, false), Kind::Fn) => call("$fnAt", vec![e]),
            (Kind::Num(32, false, false), Kind::EnumOpt { ty, .. }) if matches!(self.k(*ty), Kind::Fn) => E::Cond(b(bin("===", e.clone(), num(0))), b(E::Null), b(call("$fnAt", vec![e]))),
            (Kind::Fn, Kind::Num(32, false, false)) => call("$addrOf", vec![e]),
            (Kind::EnumOpt { ty, .. }, Kind::Num(32, false, false)) if matches!(self.k(*ty), Kind::Fn) => call("$addrOf", vec![e]),
            // (an Option of a reference to a plain value, kept as the value, as an address, `is_null` of its pointer
            // folded into it: zero for None, else the address of the pointer it makes, `Copied`)
            (Kind::EnumOpt { ty, .. }, Kind::Num(32, false, false)) if matches!(self.k(*ty), Kind::RefVal(_)) => {
                let Kind::RefVal(a) = self.k(*ty) else { unreachable!() };
                E::Cond(b(bin("===", e.clone(), E::Null)), b(num(0)), b(call("$addrOf", cx.addr_args(vec![E::New("Copied".into(), vec![e])], a))))
            }
            // (a pointer as an Option of a nonzero address, `NonNull::addr`: null is None, otherwise its address)
            (Kind::Raw(a), Kind::EnumOpt { ty, .. }) if matches!(self.k(*ty), Kind::Num(32, false, false)) => call("$optAddr", cx.addr_args(vec![e], *a)),
            (Kind::EnumOpt { ty, .. }, _) if matches!(self.k(*ty), Kind::Raw(_) | Kind::Ref(_)) => self.transmute(e, *ty, to)?,
            (_, Kind::EnumOpt { ty, .. }) if matches!(self.k(*ty), Kind::Raw(_) | Kind::Ref(_)) && matches!(f, Kind::Raw(_)) => self.transmute(e, from, *ty)?,
            // (an Option of a pointer kept otherwise, a reference to a plain value as the value, a fat pointer, a function:
            // None is the null pointer, both ways)
            (Kind::EnumOpt { ty, .. }, Kind::Raw(_) | Kind::Ref(_) | Kind::RefVal(_) | Kind::Slice(_) | Kind::Dyn | Kind::Fn) if matches!(self.k(*ty), Kind::RefVal(_) | Kind::Slice(_) | Kind::Dyn | Kind::Fn) => {
                E::Cond(b(bin("===", e.clone(), E::Null)), b(E::Null), b(self.transmute(e, *ty, to)?))
            }
            (Kind::Raw(_) | Kind::Ref(_) | Kind::RefVal(_) | Kind::Slice(_) | Kind::Dyn | Kind::Fn, Kind::EnumOpt { ty, .. }) if matches!(self.k(*ty), Kind::RefVal(_) | Kind::Slice(_) | Kind::Dyn | Kind::Fn) => {
                E::Cond(b(bin("===", e.clone(), E::Null)), b(E::Null), b(self.transmute(e, from, *ty)?))
            }
            // an enum kept as null-or-payload, as its bytes: the niche value for null, else the payload
            (Kind::EnumOpt { some, ty, .. }, Kind::Num(n, _, false)) if *n <= 32 && matches!(self.k(*ty), Kind::Bool | Kind::Num(_, _, false)) && cx.niche_of_null(from, VariantIdx::from_u32(1 - some.as_u32())).is_some() => {
                let nv = cx.niche_of_null(from, VariantIdx::from_u32(1 - some.as_u32())).unwrap();
                let pay = if matches!(self.k(*ty), Kind::Bool) { E::Cond(b(e.clone()), b(num(1)), b(num(0))) } else { e.clone() };
                E::Cond(b(bin("===", e, E::Null)), b(num(nv as u32)), b(pay))
            }
            (Kind::Num(n, _, false), Kind::EnumOpt { some, ty, .. }) if *n <= 32 && matches!(self.k(*ty), Kind::Bool | Kind::Num(_, _, false)) && cx.niche_of_null(to, VariantIdx::from_u32(1 - some.as_u32())).is_some() => {
                let nv = cx.niche_of_null(to, VariantIdx::from_u32(1 - some.as_u32())).unwrap();
                let pay = if matches!(self.k(*ty), Kind::Bool) { bin("!==", e.clone(), num(0)) } else { e.clone() };
                E::Cond(b(bin("===", e, num(nv as u32))), b(E::Null), b(pay))
            }
            (Kind::Num(..), Kind::EnumOpt { ty, .. }) if matches!(self.k(*ty), Kind::Num(..)) => E::Cond(b(bin("===", e.clone(), num(0))), b(E::Null), b(e)),
            (Kind::EnumOpt { ty, .. }, Kind::Num(..)) if matches!(self.k(*ty), Kind::Num(..)) => E::Cond(b(bin("===", e.clone(), E::Null)), b(num(0)), b(e)),
            (Kind::Big(..), Kind::EnumOpt { ty, .. }) if matches!(self.k(*ty), Kind::Big(..)) => E::Cond(b(bin("===", e.clone(), E::Big("0".into()))), b(E::Null), b(e)),
            (Kind::EnumOpt { ty, .. }, Kind::Big(..)) if matches!(self.k(*ty), Kind::Big(..)) => E::Cond(b(bin("===", e.clone(), E::Null)), b(E::Big("0".into())), b(e)),
            (Kind::Num(32, _, true), Kind::Num(32, s, false)) => call(if *s { "$f32i" } else { "$f32u" }, vec![e]),
            (Kind::Num(32, _, false), Kind::Num(32, _, true)) => call("$u32f", vec![e]),
            (Kind::Num(64, _, true), Kind::Big(64, s)) => call(if *s { "$f64i" } else { "$f64u" }, vec![e]),
            (Kind::Big(64, _), Kind::Num(64, _, true)) => call("$u64f", vec![e]),
            (Kind::Num(..) | Kind::Bool, Kind::Num(..) | Kind::Bool) | (Kind::Big(..), Kind::Big(..)) => self.int_cast(e, &f, &t)?,
            (Kind::Num(_, false, _), Kind::EnumNum) | (Kind::EnumNum, Kind::EnumNum) => match cx.layout(to).size.bytes() { 1 => wrap(e, &Kind::Num(8, true, false)), _ => e },
            (Kind::Num(..), Kind::EnumNum) => e,
            (Kind::EnumNum, Kind::Num(..)) => wrap(e, &t),
            (Kind::EnumNum, Kind::Big(..)) => self.int_cast(e, &Kind::Num(32, cx.enum_signed(cx.peel(from)), false), &t)?,
            (Kind::Big(..), Kind::EnumNum) => self.int_cast(e, &f, &Kind::Num(32, cx.enum_signed(cx.peel(to)), false))?,
            (Kind::Num(32, false, false), Kind::Raw(c)) => if e == num(0) { E::Null } else { let _ = c; call("$addr", vec![e]) },
            // (core's `Alignment`, a fieldless enum of powers of two, as a dangling pointer: `NonNull::dangling()`)
            (Kind::EnumNum, Kind::Raw(_)) if cx.layout(from).size.bytes() == 4 => call("$addr", vec![e]),
            // (core's `ptr.addr()`, which `NonNull::new` uses to test for null: a made-up address answers too)
            (Kind::Raw(a) | Kind::Ref(a), Kind::Num(32, false, false)) => call("$addrOf", cx.addr_args(vec![e], *a)),
            (Kind::Raw(a) | Kind::Ref(a), Kind::Num(..) | Kind::Big(..)) => self.int_cast(call("$addrOf", cx.addr_args(vec![e], *a)), &Kind::Num(32, false, false), &t)?,
            // an array of plain structs and an array of numbers meet in bytes, through the struct's layout (`$bits` would
            // take the objects for references, and give their addresses)
            (Kind::Arr(a, _), Kind::Arr(c, m)) if matches!(self.k(*a), Kind::Struct) && !matches!(self.k(*c), Kind::Struct) => {
                let l = self.byte_layout(*a, 0).ok_or_else(|| format!("transmute {from} to {to}: {a} as bytes"))?;
                let bytes = call("$structsToBytes", vec![e, l]);
                let _ = m;
                if matches!(self.k(*c), Kind::Bool) { call("$bools", vec![bytes]) } else if cx.storage(*c) == "Uint8Array" { bytes } else { call("$bits", vec![bytes, glob(cx.storage(*c))]) }
            }
            (Kind::Arr(a, _), Kind::Arr(c, m)) if matches!(self.k(*c), Kind::Struct) && !matches!(self.k(*a), Kind::Struct) => {
                let l = self.byte_layout(*c, 0).ok_or_else(|| format!("transmute {from} to {to}: bytes as {c}"))?;
                let bytes = if cx.storage(*a) == "Uint8Array" { e } else { call("$bits", vec![e, glob("Uint8Array")]) };
                call("$bytesToStructs", vec![bytes, l, num(*m as u32)])
            }
            // an array of Options of a number or bool kept as null-or-value, with a niche for None (`Option<NonZeroU8>`,
            // `Option<bool>`): None as the niche's value, and back
            (Kind::Arr(a, _), Kind::Arr(c, _)) if self.niche_elem(*a).is_some() && !matches!(self.k(*c), Kind::EnumOpt { .. }) => {
                let (nv, _) = self.niche_elem(*a).unwrap();
                let bytes = Ty::new_array(cx.tcx, cx.tcx.types.u8, cx.layout(from).size.bytes());
                self.transmute(call("$nicheOut", vec![e, num(nv as u32), glob(cx.storage(cx.tcx.types.u8))]), bytes, to)?
            }
            (Kind::Arr(a, _), Kind::Arr(c, m)) if self.niche_elem(*c).is_some() && !matches!(self.k(*a), Kind::EnumOpt { .. }) => {
                let (nv, b) = self.niche_elem(*c).unwrap();
                let bytes = Ty::new_array(cx.tcx, cx.tcx.types.u8, cx.layout(to).size.bytes());
                call("$nicheIn", vec![self.transmute(e, from, bytes)?, num(nv as u32), E::Bool(b), num(*m as u32)])
            }
            (Kind::Arr(a, _), Kind::Num(..) | Kind::Big(..)) if self.niche_elem(*a).is_some() => {
                let (nv, _) = self.niche_elem(*a).unwrap();
                let bytes = Ty::new_array(cx.tcx, cx.tcx.types.u8, cx.layout(from).size.bytes());
                self.transmute(call("$nicheOut", vec![e, num(nv as u32), glob("Uint8Array")]), bytes, to)?
            }
            (Kind::Num(..) | Kind::Big(..), Kind::Arr(c, m)) if self.niche_elem(*c).is_some() => {
                let (nv, b) = self.niche_elem(*c).unwrap();
                let bytes = Ty::new_array(cx.tcx, cx.tcx.types.u8, cx.layout(to).size.bytes());
                call("$nicheIn", vec![self.transmute(e, from, bytes)?, num(nv as u32), E::Bool(b), num(*m as u32)])
            }
            (Kind::Arr(a, _), Kind::Num(..) | Kind::Big(..)) | (Kind::Num(..) | Kind::Big(..), Kind::Arr(a, _)) if matches!(self.k(*a), Kind::EnumOpt { .. } | Kind::EnumAny(_) | Kind::EnumClass | Kind::EnumErr { .. }) => return Err(format!("transmute {from} to {to}: an array of values that have no bytes here")),
            // (other enums kept as JS values have no bytes here: refused, rather than read as numbers)
            (Kind::Arr(a, n), Kind::Arr(c, m)) if !(n == m && cx.storage(*a) == cx.storage(*c) && cx.layout(*a).size == cx.layout(*c).size) && [*a, *c].iter().any(|x| matches!(self.k(*x), Kind::EnumOpt { .. } | Kind::EnumAny(_) | Kind::EnumClass | Kind::EnumErr { .. } | Kind::Vec(_) | Kind::Slice(_) | Kind::Dyn)) => return Err(format!("transmute {from} to {to}: an array of values that have no bytes here")),
            // (an array of arrays from a flat one, by value: the flat one, of the rows' element type, cut into rows)
            (Kind::Arr(a, n), Kind::Arr(c, m)) if matches!(self.k(*c), Kind::Arr(..)) && !matches!((self.k(*a), self.k(*c)), (Kind::Arr(_, i), Kind::Arr(_, j)) if i == j) => {
                let Kind::Arr(c2, k) = self.k(*c) else { unreachable!() };
                let _ = n;
                let flat = Ty::new_array(cx.tcx, c2, k * *m);
                call("$rows", vec![self.transmute(e, from, flat)?, num(k as u32)])
            }
            (Kind::Arr(a, n), Kind::Arr(c, m)) => if n == m && cx.storage(*a) == cx.storage(*c) { e } else if matches!(self.k(*c), Kind::Bool) { call("$bools", vec![call("$bits", vec![e, glob("Uint8Array")])]) } else { call("$bits", vec![e, glob(cx.storage(*c))]) },
            (Kind::Arr(..), Kind::Big(128, sg)) => call("$u128of", vec![call("$bits", vec![e, glob("BigUint64Array")]), E::Bool(*sg)]),
            (Kind::Big(128, _), Kind::Arr(c, _)) => call("$bits", vec![call("$u128", vec![e]), glob(cx.storage(*c))]),
            (Kind::Num(8, ..), Kind::Arr(..)) if cx.layout(from).size.bytes() == 1 => E::Call(b(E::Mem(b(glob(cx.storage(from))), "of".into())), vec![e]),
            // [x; 4] read as a u32, and [x; 8] as a u64
            (Kind::Arr(..), Kind::Num(32, false, false)) if fill_byte(&e).is_some() => bin(">>>", call("Math.imul", vec![fill_byte(&e).unwrap(), num(0x01010101)]), num(0)),
            (Kind::Arr(..), Kind::Num(..) | Kind::Big(..)) => call("$readNum", vec![e, glob(cx.storage(to))]),
            (Kind::Num(..) | Kind::Big(..), Kind::Arr(c, _)) if matches!(self.k(*c), Kind::Bool) => call("$bools", vec![call("$bits", vec![E::Call(b(E::Mem(b(glob(cx.storage(from))), "of".into())), vec![e]), glob("Uint8Array")])]),
            (Kind::Num(..) | Kind::Big(..), Kind::Arr(c, _)) => call("$bits", vec![E::Call(b(E::Mem(b(glob(cx.storage(from))), "of".into())), vec![e]), glob(cx.storage(*c))]),
            (Kind::Struct, Kind::Struct) | (Kind::EnumClass, Kind::EnumClass) if from.ty_adt_def().map(|a| a.did()) == to.ty_adt_def().map(|a| a.did()) => e,
            _ => return Err(format!("transmute {from} ({f:?}) to {to} ({t:?})")),
        })
    }

    /// A one-byte Option of a number or bool kept as null-or-value, with a niche for None: the niche's value, and whether
    /// the payload is a bool
    fn niche_elem(&self, t: Ty<'tcx>) -> Option<(u128, bool)> {
        let cx = self.cx;
        let Kind::EnumOpt { some, ty, .. } = self.k(t) else { return None };
        if cx.layout(t).size.bytes() != 1 { return None }
        let b = matches!(self.k(ty), Kind::Bool);
        if !b && !matches!(self.k(ty), Kind::Num(8, false, false) | Kind::EnumNum) { return None }
        cx.niche_of_null(cx.peel(t), VariantIdx::from_u32(1 - some.as_u32())).map(|n| (n, b))
    }
    /// `$layout(Class, size, [[field, offset, kind]])` for a struct made of numbers, bools, pointers, byte arrays and such structs.
    fn byte_layout(&self, t: Ty<'tcx>, depth: u32) -> Option<E> {
        // (a newtype is its field, as `k` sees it: core's `Unaligned<T>` in read_unaligned is a `T`)
        let t = self.cx.peel(t);
        let cx = self.cx; let l = cx.layout(t);
        if depth > 4 || !matches!(self.k(t), Kind::Struct) || !cx.sized(t) { return None }
        let mut fs = vec![];
        for (i, (n, ft)) in cx.fields(t, FIRST_VARIANT).into_iter().enumerate() {
            if cx.void(ft) { continue }
            let (o, sz) = (l.fields.offset(i).bytes() as u32, cx.layout(ft).size.bytes() as u32);
            let k = match self.k(ft) {
                Kind::Num(..) | Kind::Big(..) | Kind::EnumNum => glob(&format!("$D.{}", cx.storage(ft))),
                Kind::Bool => glob("$D.bool"),
                Kind::Raw(_) | Kind::Ref(_) if sz == 4 => E::Str("ptr".into()),
                Kind::Arr(x, _) if matches!(self.k(x), Kind::Num(8, ..)) => num(sz),
                Kind::Struct => self.byte_layout(ft, depth + 1)?,
                _ => return None,
            };
            fs.push(E::Arr(vec![E::Str(n), num(o), k]));
        }
        Some(call("$layout", vec![glob(&cx.class(t)), num(l.size.bytes() as u32), E::Arr(fs)]))
    }
    /// The bytes of a value of `t` as a whole (rt.js layouts): a plain struct's, or an array of numbers'.
    fn elem_layout(&self, t: Ty<'tcx>) -> Option<E> {
        let cx = self.cx; let t = cx.peel(t);
        match self.k(t) {
            Kind::Struct => self.byte_layout(t, 0),
            Kind::Arr(a, n) if matches!(self.k(a), Kind::Num(..) | Kind::Big(..)) && cx.storage(a) != "Array" => Some(call("$arrLayout", vec![glob(&format!("$D.{}", cx.storage(a))), num(n as u32)])),
            _ => None,
        }
    }
    /// Whether a struct holds an array, in a field or a field's field.
    fn has_arr_field(&self, t: Ty<'tcx>, depth: u32) -> bool {
        let cx = self.cx; let t = cx.peel(t);
        depth < 4 && matches!(self.k(t), Kind::Struct) && cx.sized(t) && cx.fields(t, FIRST_VARIANT).into_iter().any(|(_, ft)| match self.k(ft) { Kind::Arr(..) => true, Kind::Struct => self.has_arr_field(ft, depth + 1), _ => false })
    }
    /// An Option of a number up to 32 bits kept as null-or-payload, with a niche for None: that niche's value.
    fn opt_niche(&self, t: Ty<'tcx>) -> Option<u128> {
        let cx = self.cx; let t = cx.peel(t);
        let Kind::EnumOpt { some, ty, .. } = self.k(t) else { return None };
        if !matches!(self.k(ty), Kind::Num(n, _, false) if n <= 32) { return None }
        cx.niche_of_null(t, VariantIdx::from_u32(1 - some.as_u32()))
    }
    /// Reads a plain struct of numbers, pointers and byte arrays out of bytes.
    fn struct_from_bytes(&self, e: E, t: Ty<'tcx>) -> R<E> {
        let t = self.cx.peel(t);
        let cx = self.cx; let l = cx.layout(t);
        let mut a = vec![];
        for (i, (_, ft)) in cx.fields(t, FIRST_VARIANT).into_iter().enumerate() {
            if cx.void(ft) { continue }
            let (o, sz) = (l.fields.offset(i).bytes() as u32, cx.layout(ft).size.bytes() as u32);
            a.push(match self.k(ft) {
                Kind::Num(..) | Kind::Big(..) | Kind::Bool | Kind::EnumNum => call("$rdBytes", vec![e.clone(), num(o), glob(&format!("$D.{}", if self.k(ft) == Kind::Bool { "bool" } else { cx.storage(ft) }))]),
                Kind::Raw(_) | Kind::Ref(_) if sz == 4 => call("$addr", vec![call("$rdBytes", vec![e.clone(), num(o), glob("$D.Uint32Array")])]),
                Kind::Arr(x, _) if cx.layout(x).size.bytes() == 1 => mcall(e.clone(), "slice", vec![num(o), num(o + sz)]),
                // (an Option of a nonzero number, null or the payload: None where the niche value is)
                Kind::EnumOpt { ty, .. } if self.opt_niche(ft).is_some() => call("$unNiche", vec![call("$rdBytes", vec![e.clone(), num(o), glob(&format!("$D.{}", cx.storage(ty)))]), num(self.opt_niche(ft).unwrap() as u32)]),
                k => return Err(format!("bytes as {t}: field {ft} ({k:?})")),
            });
        }
        Ok(E::New(cx.class(t), a))
    }
    fn struct_to_bytes(&self, e: E, t: Ty<'tcx>) -> R<E> {
        let t = self.cx.peel(t);
        let cx = self.cx; let l = cx.layout(t);
        let mut parts = vec![];
        for (i, (n, ft)) in cx.fields(t, FIRST_VARIANT).into_iter().enumerate() {
            if cx.void(ft) { continue }
            let o = l.fields.offset(i).bytes() as u32;
            let v = mem(e.clone(), &n);
            parts.push(E::Arr(vec![num(o), match self.k(ft) {
                Kind::Num(..) | Kind::Big(..) | Kind::Bool | Kind::EnumNum => E::Arr(vec![glob(&format!("$D.{}", if self.k(ft) == Kind::Bool { "bool" } else { cx.storage(ft) })), v]),
                Kind::Raw(a) | Kind::Ref(a) => E::Arr(vec![glob("$D.Uint32Array"), call("$addrOf", cx.addr_args(vec![v], a))]),
                Kind::Arr(..) => E::Arr(vec![E::Null, v]),
                Kind::EnumOpt { ty, .. } if self.opt_niche(ft).is_some() => E::Arr(vec![glob(&format!("$D.{}", cx.storage(ty))), E::Cond(b(bin("===", v.clone(), E::Null)), b(num(self.opt_niche(ft).unwrap() as u32)), b(v))]),
                k => return Err(format!("{t} as bytes: field {ft} ({k:?})")),
            }]));
        }
        Ok(call("$wrBytes", vec![num(l.size.bytes() as u32), E::Arr(parts)]))
    }
    pub fn unsize(&self, e: E, from: Ty<'tcx>, to: Ty<'tcx>) -> R<E> {
        let cx = self.cx;
        // `NonNull` holds a pattern type (`*const T is !null`): unsize the pointer inside
        if let (ty::Pat(f, _), ty::Pat(t, _)) = (from.kind(), to.kind()) { return self.unsize(e, *f, *t) }
        let (Some(fi), Some(ti)) = (from.builtin_deref(true), to.builtin_deref(true)) else {
            // a struct holding the pointer (Rc, Pin, ...)
            let (pf, pt) = (cx.peel(from), cx.peel(to));
            if (pf, pt) != (from, to) { return self.unsize(e, pf, pt) }
            return Err(format!("unsize {from} to {to}"));
        };
        match (fi.kind(), ti.kind()) {
            (ty::Array(el, n), ty::Slice(_)) => {
                let n = n.try_to_target_usize(cx.tcx).unwrap_or(0);
                let _ = el;
                // (a raw pointer to an array is the array itself (`&raw const (*leaf).keys`, std's BTreeMap), a window into a
                // flattened one, or a pointer object: rt.js `$arrSlice` takes each as `$arrPtr` does)
                Ok(if matches!(cx.kind(from), Kind::Raw(_)) { call("$arrSlice", vec![e, num(n as u32)]) } else { E::New("Slice".into(), vec![e, num(0), num(n as u32)]) })
            }
            // (an upcast keeps the vtable, which has every supertrait's methods; to `dyn Fn`/`dyn FnMut` from another
            // trait, the function calling its slot)
            (ty::Dynamic(..), ty::Dynamic(..)) => Ok(match (cx.fn_dyn_pointee(fi), cx.fn_dyn_pointee(ti)) { (a, Some(m)) if a != Some(m) => call("$asFn", vec![e, num(m)]), _ => e }),
            (_, ty::Dynamic(preds, ..)) => {
                let p = match cx.kind(from) { Kind::RefVal(_) => E::New("Cell".into(), vec![e]), _ => e };
                Ok(cx.dyn_ptr(to, p, cx.vtable(fi, preds.principal())?))
            }
            (ty::Adt(a, _), ty::Adt(c, _)) if a == c => {
                // the object is the same; a slice tail knows its own length, a trait object tail needs the vtable
                let (mut x, mut y) = (fi, ti);
                while let (ty::Adt(a, ga), ty::Adt(_, gc)) = (x.kind(), y.kind()) { let l = a.non_enum_variant().fields.iter().last().unwrap(); x = cx.field_ty(l, *ga); y = cx.field_ty(l, *gc) }
                match y.kind() { ty::Dynamic(preds, ..) => Ok(E::New("Dyn".into(), vec![e, cx.vtable(x, preds.principal())?])), _ => Ok(e) }
            }
            _ => Err(format!("unsize {from} to {to}")),
        }
    }

    pub fn aggregate(&mut self, kind: &AggregateKind<'tcx>, ops: Vec<E>, tys: Vec<Ty<'tcx>>, t: Ty<'tcx>) -> R<E> {
        let cx = self.cx;
        if let AggregateKind::Array(e) = kind { return Ok(cx.array_lit(*e, ops)) }
        if let AggregateKind::RawPtr(..) = kind {
            let mut it = ops.into_iter(); let (p, m) = (it.next().unwrap(), it.next().unwrap());
            return Ok(match cx.kind(t) {
                // the data pointer may still point at another type (`slice_from_raw_parts(p.cast::<u8>(), n)` folded)
                Kind::Slice(e) => {
                    let p = match tys.first().map(|pt| (*pt, cx.kind(*pt))) { Some((pt, Kind::Raw(a) | Kind::Ref(a))) if cx.peel(a) != cx.peel(e) && cx.sized(a) => self.raw_cast(p, pt, if matches!(t.kind(), ty::RawPtr(_, m) if m.is_mut()) { Ty::new_mut_ptr(cx.tcx, e) } else { Ty::new_imm_ptr(cx.tcx, e) }, a, e), _ => p };
                    call("$slice", vec![p, m])
                }
                Kind::Dyn => cx.dyn_ptr(t, p, m),
                // a thin pointer rebuilt from `*mut ()` (`with_metadata_of`, Arc's allocation as its ArcInner): the
                // cast to the new pointee is still a cast, into raw memory when that is what it points at
                Kind::Raw(b) | Kind::Ref(b) if cx.sized(b) => match tys.first().map(|pt| cx.kind(*pt)) {
                    Some(Kind::Raw(a) | Kind::Ref(a)) if cx.sized(a) && cx.peel(a) != cx.peel(b) => self.ptr_cast(p, a, b),
                    _ => p,
                },
                _ => p,
            });
        }
        let (v, union_field) = match kind { AggregateKind::Adt(_, v, _, _, u) => (*v, *u), _ => (FIRST_VARIANT, None) };
        let k = cx.kind(t);
        if let (Some(u), true) = (union_field, cx.byte_union(t)) {
            let ft = cx.peel(cx.fields(t, FIRST_VARIANT)[u.as_usize()].1);
            if matches!(cx.kind(ft), Kind::Struct) {
                let l = self.byte_layout(ft, 0).ok_or_else(|| format!("union member {ft} as bytes"))?;
                return Ok(call("$unionOfStruct", vec![num(cx.layout(t).size.bytes() as u32), l, ops.into_iter().next().unwrap_or(E::Undef)]));
            }
            let c = match cx.kind(ft) { Kind::Arr(e, _) => cx.storage(e), _ => cx.storage(ft) };
            return Ok(call("$unionOf", vec![num(cx.layout(t).size.bytes() as u32), glob(c), ops.into_iter().next().unwrap_or(E::Undef)]));
        }
        if let Some(u) = union_field { if k == Kind::Struct { let fs = cx.fields(t, FIRST_VARIANT); let v = ops.into_iter().next().unwrap(); return Ok(E::New(cx.class(t), fs.iter().enumerate().filter(|(_, f)| !cx.void(f.1)).map(|(i, f)| if i == u.as_usize() { v.clone() } else { self.blank(f.1) }).collect())) } return Ok(match k { Kind::New(j, _) if j == u => ops.into_iter().next().unwrap(), Kind::New(_, i) => self.blank(i), _ => E::Undef }) }
        let live: Vec<E> = ops.iter().zip(&tys).filter(|(_, t)| !(cx.sized(**t) && cx.void(**t))).map(|x| x.0.clone()).collect();
        Ok(match k {
            Kind::Void => E::Undef,
            Kind::New(..) if cx.is_string(t) && matches!(&live[0], E::New(c, a) if c == "Vec" && matches!(&a[0], E::New(t, n) if t == "Uint8Array" && n[0] == num(0))) => E::New("Text".into(), vec![E::Str(String::new())]),
            Kind::New(..) => live.into_iter().next().unwrap(),
            Kind::Struct => E::New(cx.class(t), live),
            Kind::EnumNum => cx.discr(t, v),
            Kind::EnumOpt { some, .. } => if v == some { live.into_iter().next().unwrap() } else { E::Null },
            Kind::EnumErr { ok, .. } => { let x = live.into_iter().next().unwrap(); if v == ok { x } else { cx.make_err(t, x) } }
            Kind::EnumAny(_) => cx.any_value(t, v, live)?,
            // a new coroutine, not started: its upvars (the class sets the state)
            Kind::EnumClass if matches!(t.kind(), ty::Coroutine(..)) => E::New(cx.class(t), live),
            Kind::EnumClass => cx.make_variant(t, v, live),
            Kind::Vec(_) => E::New("Vec".into(), vec![mem(live[0].clone(), "b"), live[1].clone()]),
            Kind::Arr(e, n) if cx.flat_array(t).is_some() => call("$cat", vec![glob(cx.storage(e)), num(n as u32), E::Arr(live)]),
            Kind::SliceIter(_) if live.len() == 2 => call("$sliceIter", live),
            Kind::Ref(_) | Kind::Raw(_) | Kind::Slice(_) | Kind::Dyn => live.into_iter().next().unwrap_or(E::Undef),
            k => return Err(format!("building {t} ({k:?})")),
        })
    }
    /// An uninitialized value that can be filled in through pointers.
    pub fn blank(&self, t: Ty<'tcx>) -> E { self.cx.blank(t) }

    pub fn rvalue(&mut self, r: &Rvalue<'tcx>, dt: Ty<'tcx>) -> R<E> {
        let cx = self.cx;
        Ok(match r {
            Rvalue::Use(o, ..) => self.op(o)?,
            Rvalue::CopyForDeref(p) => self.read(p, true)?,
            Rvalue::Repeat(o, n) => {
                let n = n.try_to_target_usize(cx.tcx).ok_or("array length")?;
                let ty::Array(el, _) = dt.kind() else { return Err("repeat".into()) };
                let e = self.op(o)?;
                match cx.storage(*el) {
                    // a value built right here (a blank `MaybeUninit`, whose fields hold nothing to clone): built again for each
                    // element
                    "Array" if cx.needs_clone(*el) && fresh(&e) => E::Call(b(glob("Array.from")), vec![E::Obj(vec![("length".into(), num(n as u32))]), E::Arrow(vec![], vec![], Some(b(e)))]),
                    "Array" if cx.needs_clone(*el) => { cx.flag_clone(*el); call("$repeat", vec![e, num(n as u32)]) }
                    "Array" => if e == E::Undef { E::New("Array".into(), vec![num(n as u32)]) } else { mcall(E::New("Array".into(), vec![num(n as u32)]), "fill", vec![e]) },
                    s => { let a = E::New(s.into(), vec![num(n as u32)]); if e == E::Undef || e == num(0) || e == E::Big("0".into()) { a } else { mcall(a, "fill", vec![e]) } }
                }
            }
            Rvalue::Ref(_, _, p) | Rvalue::RawPtr(_, p) | Rvalue::Reborrow(_, _, p) => self.address(p, dt)?,
            Rvalue::ThreadLocalRef(d) => cx.static_ptr(*d)?,
            Rvalue::Discriminant(p) => {
                let pl = self.place(p)?;
                let ety = pl.ty;
                let d = match cx.kind(pl.ty) {
                    Kind::EnumNum => pl.e,
                    Kind::EnumOpt { some, .. } => E::Cond(b(bin("!==", pl.e, E::Null)), b(cx.discr(pl.ty, some)), b(cx.discr(pl.ty, VariantIdx::from_u32(1 - some.as_u32())))),
                    Kind::EnumErr { ok, .. } => E::Cond(b(is_err(pl.e)), b(cx.discr(pl.ty, VariantIdx::from_u32(1 - ok.as_u32()))), b(cx.discr(pl.ty, ok))),
                    Kind::EnumAny(_) => { let e = self.stable(pl.e); cx.any_discr(pl.ty, &e) }
                    Kind::EnumClass => mem(pl.e, "$tag"),
                    // an enum with one possible variant has no value here: that variant, which is not always the first
                    // (`Result<Never, ()>` is always Err)
                    _ => if pl.ty.is_enum() && pl.ty.ty_adt_def().unwrap().variants().len() > 0 {
                        let v = match &cx.layout(pl.ty).variants { rustc_abi::Variants::Single { index } => *index, _ => FIRST_VARIANT };
                        cx.discr(pl.ty, v)
                    } else { num(0) },
                };
                // (a discriminant is a 32-bit JS number; of a 64- or 128-bit type (`#[repr(u64)]`), a BigInt)
                match cx.kind(dt) { k @ Kind::Big(..) => self.int_cast(d, &Kind::Num(32, dt.is_signed() || cx.enum_signed(ety) && matches!(cx.kind(ety), Kind::EnumNum), false), &k)?, _ => d }
            }
            Rvalue::Aggregate(k, ops) => {
                let mut es = vec![]; let mut ts = vec![];
                for o in ops { es.push(self.op(o)?); ts.push(self.op_ty(o)) }
                self.aggregate(k, es, ts, dt)?
            }
            Rvalue::UnaryOp(op, o) => {
                let t = self.op_ty(o); let e = self.op(o)?; let k = self.k(t);
                match (op, &k) {
                    (UnOp::Not, Kind::Bool) => not(e),
                    (UnOp::Not, Kind::Big(..)) => wrap(E::Un("~", b(e)), &k),
                    (UnOp::Not, Kind::Num(_, true, _)) => E::Un("~", b(e)),
                    (UnOp::Not, _) => wrap(E::Un("~", b(e)), &k),
                    (UnOp::Neg, Kind::Num(_, _, true)) => E::Un("-", b(e)),
                    (UnOp::Neg, Kind::Num(..)) => wrap(E::Un("-", b(e)), &k),
                    (UnOp::Neg, _) => wrap(E::Un("-", b(e)), &k),
                    (UnOp::PtrMetadata, Kind::Slice(_)) => mem(e, "len"),
                    (UnOp::PtrMetadata, Kind::Dyn) => mem(e, "vt"),
                    (UnOp::PtrMetadata, _) => E::Undef,
                }
            }
            Rvalue::BinaryOp(op, ab) => {
                let (x, y) = &**ab;
                let (t, yt) = (self.op_ty(x), self.op_ty(y));
                let (x, y) = (self.op(x)?, self.op(y)?);
                match op {
                    BinOp::AddWithOverflow | BinOp::SubWithOverflow | BinOp::MulWithOverflow => {
                        let (v, o) = self.checked(*op, x, y, t)?;
                        if matches!(cx.kind(dt), Kind::Struct) { E::New(cx.class(dt), vec![v, o]) } else { E::Arr(vec![v, o]) }
                    }
                    _ => self.arith(*op, x, y, t, yt)?,
                }
            }
            Rvalue::Cast(k, o, to) => {
                let from = self.op_ty(o);
                let (fk, tk) = (self.k(from), self.k(*to));
                // a reference kept as its value, made a raw pointer: the pointer kept beside it
                if let (Kind::RefVal(a) | Kind::Ref(a), Kind::Raw(c), Operand::Copy(pl) | Operand::Move(pl)) = (&fk, &tk, o) {
                    if let (true, Some(&side)) = (pl.projection.is_empty(), self.addr_of.get(&pl.local)) {
                        return Ok(if cx.peel(*a) == cx.peel(*c) { E::Var(side) } else { self.ptr_cast(E::Var(side), *a, *c) });
                    }
                }
                let e = self.op(o)?;
                match k {
                    CastKind::IntToInt => {
                        // (an enum's discriminant is a 32-bit JS number, of its tag's sign: to a 64- or 128-bit integer, a BigInt)
                        if let (Kind::EnumNum, Kind::Big(..)) = (&fk, &tk) { self.int_cast(e, &Kind::Num(32, cx.enum_signed(self.cx.peel(o.ty(&self.body.local_decls, cx.tcx))), false), &tk)? }
                        else if let (Kind::EnumNum, _) = (&fk, 0) { wrap(e, &tk) } else { self.int_cast(e, &fk, &tk)? }
                    }
                    CastKind::FloatToInt => match tk {
                        Kind::Num(32, true, _) => call("$f2i32", vec![e]), Kind::Num(32, false, _) => call("$f2u32", vec![e]),
                        Kind::Num(n, s, _) => call("$f2i", vec![e, num(if s { -(1i32 << (n - 1)) } else { 0 }), num(if s { (1i32 << (n - 1)) - 1 } else { (1i32 << n) - 1 })]),
                        Kind::Big(n, s) => call("$f2big", vec![e, num(n), E::Bool(s)]),
                        _ => return Err("float cast".into()),
                    },
                    CastKind::FloatToFloat => wrap(e, &tk),
                    // a 64- or 128-bit integer to f32 rounds once, as Rust does (Number() then fround would round twice)
                    CastKind::IntToFloat if matches!(fk, Kind::Big(..)) && matches!(tk, Kind::Num(32, true, true)) => call("$big2f32", vec![e]),
                    CastKind::IntToFloat => { let x = if matches!(fk, Kind::Big(..)) { call("Number", vec![e]) } else { e }; wrap(x, &tk) }
                    CastKind::PtrToPtr | CastKind::FnPtrToPtr => match (&fk, &tk) {
                        (Kind::Slice(a), Kind::Raw(c)) => { let p = E::Ref(b(idx(mem(e.clone(), "b"), mem(e, "o")))); self.raw_cast(p, from, *to, *a, *c) }
                        (Kind::Dyn, Kind::Raw(_)) => mem(e, "p"),
                        (Kind::Raw(a), Kind::Raw(c)) => self.raw_cast(e, from, *to, *a, *c),
                        (Kind::Ref(_) | Kind::RefVal(_), Kind::Raw(_)) => self.transmute(e, from, *to)?,
                        (Kind::Dyn, Kind::Dyn) => self.dyn_cast(e, from, *to),
                        _ => e,
                    },
                    CastKind::Transmute | CastKind::BoxDerefTransmute | CastKind::Subtype => self.transmute(e, from, *to)?,
                    // the integer may be wider than an address
                    // `ptr as usize`: a made-up address (a zero-sized value's) refuses, rather than give a wrong position
                    CastKind::PointerExposeProvenance => { let a = match &fk { Kind::Raw(a) | Kind::Ref(a) => cx.addr_args(vec![e], *a), _ => vec![e] }; self.int_cast(call("$exposeAddr", a), &Kind::Num(32, false, false), &tk)? }
                    // `usize as *const T`: the pointer whose address was taken and that this address falls inside
                    CastKind::PointerWithExposedProvenance => call("$fromExposed", vec![self.int_cast(e, &fk, &Kind::Num(32, false, false))?]),
                    CastKind::PointerCoercion(c, _) => match c {
                        PointerCoercion::ReifyFnPointer(_) => {
                            let ty::FnDef(d, a) = from.kind() else { return Err("reify".into()) };
                            let a = self.inst_args(a);
                            glob(&cx.fn_name(Instance::resolve_for_fn_ptr(cx.tcx, cx.env, *d, a).ok_or("reify")?))
                        }
                        PointerCoercion::ClosureFnPointer(_) => {
                            let ty::Closure(d, a) = from.kind() else { return Err("closure pointer".into()) };
                            let f = glob(&cx.fn_name(Instance::resolve_closure(cx.tcx, *d, *a, ty::ClosureKind::FnOnce)));
                            // calls through the pointer's group pass some references as their pointers (refaddr.rs
                            // `Group`): a wrapper gives the closure their values
                            let (takes, _) = self.group_forms(crate::refaddr::fn_ptr_group(cx, *to));
                            if takes.is_empty() { f } else {
                                let sig = cx.tcx.instantiate_bound_regions_with_erased(to.fn_sig(cx.tcx));
                                let mut ps = vec![]; let mut es = vec![];
                                for (k, t) in sig.inputs().iter().enumerate() {
                                    if cx.void(*t) { continue }
                                    let v = self.tmp(); ps.push(v);
                                    es.push(if takes.contains(&k) { ref_value(cx, call("$refPtr", vec![E::Var(v), E::Bool(crate::refaddr::opt_ref(cx, *t))]), *t) } else { E::Var(v) });
                                }
                                E::Arrow(ps, vec![], Some(b(E::Call(b(f), es))))
                            }
                        }
                        PointerCoercion::Unsize => self.unsize(e, from, *to)?,
                        PointerCoercion::ArrayToPointer => call("$arrPtr", vec![e]),
                        _ => e,
                    },
                }
            }
            Rvalue::WrapUnsafeBinder(o, _) => self.op(o)?,
        })
    }
    pub fn inst_args(&self, a: &ty::Binder<'tcx, ty::GenericArgs<'tcx>>) -> ty::GenericArgs<'tcx> { self.cx.tcx.instantiate_bound_regions_with_erased(*a) }

    // ---------------- statements and calls
    fn stmt(&mut self, s: &Statement<'tcx>) -> R<()> {
        match &s.kind {
            StatementKind::Assign(a) => {
                let (p, r) = &**a;
                let dt = p.ty(&self.body.local_decls, self.cx.tcx).ty;
                if let Rvalue::Discriminant(q) = r { let t = q.ty(&self.body.local_decls, self.cx.tcx).ty; if p.projection.is_empty() && t.is_enum() { self.discr_of.insert(p.local, t); } }
                // a reference that keeps its pointer beside its value (`side_pointers`): the pointer, from where it comes
                if let (true, Some(&side)) = (p.projection.is_empty(), self.addr_of.get(&p.local)) {
                    let from = |l: Local| self.addr_of.get(&l).map(|v| E::Var(*v));
                    let ptr = match r {
                        // `&*m`: m's
                        Rvalue::Ref(_, _, q) if q.projection.len() == 1 && matches!(q.projection[0], ProjectionElem::Deref) && from(q.local).is_some() => from(q.local),
                        Rvalue::Ref(_, _, q) => { let inner = dt.builtin_deref(true).ok_or("a reference's pointee")?; Some(self.side_ptr(q, inner)?) }
                        // a field of a local aggregate that keeps its reference's pointer: that field's
                        Rvalue::Use(Operand::Copy(q) | Operand::Move(q), _) if matches!(q.projection.as_slice(), [ProjectionElem::Field(..)]) && self.field_side.contains_key(&(q.local, match q.projection[0] { ProjectionElem::Field(k, _) => k, _ => unreachable!() })) => {
                            let ProjectionElem::Field(k, _) = q.projection[0] else { unreachable!() };
                            Some(E::Var(self.field_side[&(q.local, k)]))
                        }
                        // a copy, or an Option's payload: that local's; `const None`: none
                        Rvalue::Use(Operand::Copy(q) | Operand::Move(q), _) => from(q.local),
                        Rvalue::Use(Operand::Constant(c), _) if crate::refaddr::opt_ref(self.cx, dt) && crate::refaddr::is_null_const(self.cx, c) => Some(E::Null),
                        Rvalue::Use(o @ Operand::Constant(_), _) => Some(self.const_ptr(o)?),
                        // `Some(m)`: m's; `None`: none
                        Rvalue::Aggregate(_, ops) if ops.len() == 1 => match &ops[rustc_abi::FieldIdx::from_usize(0)] { Operand::Copy(q) | Operand::Move(q) if q.projection.is_empty() => from(q.local), _ => None },
                        Rvalue::Aggregate(_, ops) if ops.is_empty() => Some(E::Null),
                        _ => None,
                    };
                    // (side_pointers chose it only where every assignment gives one)
                    let ptr = ptr.ok_or("a reference's pointer: none here (refaddr)")?;
                    self.cur.push(S::Assign(E::Var(side), ptr));
                }
                // a local aggregate whose fields keep their references' pointers (refaddr.rs `agg_assign`): theirs
                if !self.field_side.is_empty() { self.field_ptrs(p, r)? }
                // a raw pointer to a field whose address is used: a `SubField` of its owner's pointer
                if let (true, Rvalue::RawPtr(_, q)) = (p.projection.is_empty() && self.raw_fields.contains(&p.local), r) {
                    let inner = dt.builtin_deref(true).ok_or("a raw pointer's pointee")?;
                    let v = self.side_ptr(q, inner)?;
                    return self.store(p, v)
                }
                let v = self.rvalue(r, dt)?;
                self.store(p, v)
            }
            StatementKind::SetDiscriminant { place, variant_index } => {
                let pl = self.place(place)?;
                match self.cx.kind(pl.ty) {
                    Kind::EnumNum => { let d = self.cx.discr(pl.ty, *variant_index); self.cur.push(S::Assign(pl.e, d)) }
                    Kind::EnumOpt { some, .. } => if *variant_index != some { self.cur.push(S::Assign(pl.e, E::Null)) },
                    // (rustc builds enums whole: an Err written a field at a time, over what may be an Ok value, is not
                    // expected; refused rather than guessed)
                    Kind::EnumErr { ok, .. } => if *variant_index != ok { return Err(format!("{} set to Err in place", pl.ty)) },
                    // a variant with a value is that value, written already; one without is a constant
                    Kind::EnumAny(arms) => if arms.iter().any(|a| a.v == *variant_index && a.field.is_none()) { let c = self.cx.any_value(pl.ty, *variant_index, vec![])?; self.cur.push(S::Assign(pl.e, c)) },
                    Kind::EnumClass => { let d = self.cx.discr(pl.ty, *variant_index); self.cur.push(S::Assign(mem(pl.e, "$tag"), d)) }
                    _ => {}
                }
                Ok(())
            }
            StatementKind::Intrinsic(i) => match &**i {
                NonDivergingIntrinsic::Assume(_) => Ok(()),
                NonDivergingIntrinsic::CopyNonOverlapping(c) => {
                    let (s, d, n) = (self.op(&c.src)?, self.op(&c.dst)?, self.op(&c.count)?);
                    let t = self.op_ty(&c.src).builtin_deref(true).unwrap();
                    // a Copy value kept as an object is duplicated (to_vec, copy_from_slice); anything else is moved
                    if !self.cx.void(t) {
                        let dupl = self.cx.needs_clone(t) && self.cx.copyable(t);
                        if dupl { self.cx.flag_clone(t) }
                        let arrs = matches!(self.cx.kind(self.cx.peel(t)), Kind::Arr(..));
                        self.cur.push(S::Expr(call(if arrs { "$copyArrs" } else if dupl { "$copyDup" } else { "$copy" }, vec![s, d, n])))
                    }
                    Ok(())
                }
            },
            _ => Ok(()),
        }
    }

    pub fn drop_place(&mut self, p: &Place<'tcx>) -> R<()> {
        let cx = self.cx;
        let t = p.ty(&self.body.local_decls, cx.tcx).ty;
        if !cx.drop_matters(t) { return Ok(()) }
        let pl = self.place(p)?;
        let e = self.drop_expr(t, pl.e, p)?;
        self.cur.push(S::Expr(e));
        Ok(())
    }
    fn drop_expr(&mut self, t: Ty<'tcx>, e: E, p: &Place<'tcx>) -> R<E> {
        let cx = self.cx;
        if let ty::Dynamic(..) = t.kind() { return Ok(call("$dropDyn", vec![e])) }
        let g = glob(&cx.fn_name(Instance::resolve_drop_glue(cx.tcx, t)));
        let arg = match cx.kind(Ty::new_mut_ptr(cx.tcx, t)) {
            Kind::Slice(_) => e,
            _ if cx.void(t) => E::New("Addr".into(), vec![num(1)]),
            _ if cx.ind(t) => { cx.flag_raw(t); e }
            _ => { let _ = p; match e { E::Mem(..) | E::Idx(..) => E::Ref(b(e)), e => E::New("Cell".into(), vec![e]) } }
        };
        Ok(E::Call(b(g), vec![arg]))
    }

    /// Arguments of a call, flattened for closures, without the ones that hold nothing.
    fn call_args(&mut self, args: &[rustc_span::Spanned<Operand<'tcx>>], abi: ExternAbi) -> R<Vec<(E, Ty<'tcx>)>> {
        let cx = self.cx;
        let mut out = vec![];
        for (i, a) in args.iter().enumerate() {
            let t = self.op_ty(&a.node);
            let e = self.op(&a.node)?;
            if abi == ExternAbi::RustCall && i + 1 == args.len() {
                let ty::Tuple(ts) = t.kind() else { return Err("rust-call".into()) };
                match cx.kind(t) {
                    Kind::Void => for x in ts.iter() { out.push((E::Undef, x)) },
                    Kind::New(j, _) => for (n, x) in ts.iter().enumerate() { out.push((if n == j.as_usize() { e.clone() } else { E::Undef }, x)) },
                    _ => {
                        let e = if let E::New(_, a) = &e { let mut a = a.clone().into_iter(); for x in ts.iter() { out.push((if cx.void(x) { E::Undef } else { a.next().unwrap() }, x)) } continue } else { e };
                        let v = self.tmp(); self.cur.push(S::Assign(E::Var(v), e));
                        for (n, x) in ts.iter().enumerate() { out.push((if cx.void(x) { E::Undef } else { mem(E::Var(v), &format!("_{n}")) }, x)) }
                    }
                }
                continue;
            }
            out.push((e, t));
        }
        Ok(out)
    }

    /// The pointer to a constant reference's place: one cell per constant, made once (refaddr.rs, `Def::Root`)
    fn const_ptr(&mut self, o: &Operand<'tcx>) -> R<E> {
        let v = self.op(o)?;
        // (a constant reference to an object: the object, which is its own pointer)
        // (its class gets `$v`, as for any object used as its own pointer)
        if crate::refaddr::refobj(self.cx, self.op_ty(o)) { if let Some(i) = self.op_ty(o).builtin_deref(true) { self.cx.flag_raw(i) } return Ok(v) }
        Ok(glob(&self.cx.hoist(&format!("refconst {v:?}"), "REFC", E::New("Cell".into(), vec![v]))))
    }
    fn do_call(&mut self, func: &Operand<'tcx>, args: &[rustc_span::Spanned<Operand<'tcx>>], dest: &Place<'tcx>, si: SourceInfo) -> R<()> {
        let cx = self.cx;
        let ft = self.op_ty(func);
        let dt = dest.ty(&self.body.local_decls, cx.tcx).ty;
        let (inst, abi) = match ft.kind() {
            ty::FnDef(d, a) => {
                let a = self.inst_args(a);
                let i = Instance::expect_resolve(cx.tcx, cx.env, *d, a, si.span);
                (Some(i), cx.tcx.fn_sig(*d).skip_binder().abi())
            }
            ty::FnPtr(_, h) => (None, h.abi()),
            _ => return Err(format!("call of {ft}")),
        };
        let Some(mut inst) = inst else {
            let f = self.op(func)?;
            let mut a = self.call_args(args, abi)?;
            // a call through a function pointer whose group takes pointers (refaddr.rs `Group`)
            let (takes, ret) = self.group_forms(crate::refaddr::fn_ptr_group(cx, ft));
            self.ptr_args(&mut a, func, args, &takes)?;
            let a = a.into_iter().filter(|(_, t)| !cx.void(*t)).map(|x| x.0).collect();
            return if ret { self.ptr_result(E::Call(b(f), a), dest, dt) } else { self.store(dest, E::Call(b(f), a)) };
        };
        match inst.def {
            InstanceKind::Intrinsic(d) => {
                let name = cx.tcx.intrinsic(d).map(|i| i.name.to_string()).unwrap_or_default();
                let a = self.call_args(args, abi)?;
                match crate::intrinsics::intrinsic(self, &name, inst, a.clone(), dt, si)? {
                    Some(v) => return self.store(dest, v),
                    None => {
                        // use the fallback body, if the intrinsic has one
                        if cx.tcx.intrinsic(d).is_some_and(|i| i.must_be_overridden) { return Err(format!("intrinsic {name}")) }
                        inst = Instance::new_raw(d, inst.args);
                    }
                }
            }
            InstanceKind::LlvmIntrinsic(_) => return Err("LLVM intrinsic".into()),
            InstanceKind::Virtual(d, _) => {
                let mut a = self.call_args(args, abi)?;
                let (takes, ret) = self.group_forms(crate::refaddr::virtual_group(cx, inst));
                self.ptr_args(&mut a, func, args, &takes)?;
                let m = cx.method(d);
                let mut it = a.into_iter();
                let recv = it.next().unwrap();
                // `dyn Fn`/`dyn FnMut` called through its own slot: the pointer is that function (rep.rs, `fn_dyn`)
                let li = cx.tcx.lang_items();
                let own = match cx.fn_dyn(recv.1) { Some(0) => li.fn_trait(), Some(_) => li.fn_mut_trait(), None => None };
                if own.is_some_and(|tr| cx.tcx.trait_of_assoc(d) == Some(tr)) {
                    let args: Vec<E> = it.filter(|(_, t)| !cx.void(*t)).map(|x| x.0).collect();
                    return self.store(dest, E::Call(b(recv.0), args));
                }
                let recv_e = match recv.0 { e @ (E::Var(_) | E::Mem(..)) => e, e => { let v = self.tmp(); self.cur.push(S::Assign(E::Var(v), e)); E::Var(v) } };
                let mut args: Vec<E> = vec![mem(recv_e.clone(), "p")];
                args.extend(it.filter(|(_, t)| !cx.void(*t)).map(|x| x.0));
                let c = E::Call(b(E::Mem(b(mem(recv_e, "vt")), m)), args);
                return if ret { self.ptr_result(c, dest, dt) } else { self.store(dest, c) };
            }
            InstanceKind::Shim(ShimKind::DropGlue(_, None)) => return Ok(()),
            InstanceKind::Shim(ShimKind::DropGlue(_, Some(t))) if !cx.drop_matters(t) => return Ok(()),
            InstanceKind::Shim(ShimKind::DropGlue(_, Some(t))) if t.is_trait() => { let a = self.op(&args[0].node)?; self.cur.push(S::Expr(call("$dropDyn", vec![a]))); return Ok(()) }
            _ => {}
        }
        let mut a = self.call_args(args, abi)?;
        if cx.fn_closure(inst) {
            // an Fn closure called through FnMut: the body takes `&self`
            if let ty::Ref(_, i, m) = a[0].1.kind() { if m.is_mut() { let rt = Ty::new_imm_ref(cx.tcx, cx.tcx.lifetimes.re_erased, *i); if matches!(cx.kind(rt), Kind::RefVal(_)) { a[0] = (deref(a[0].0.clone()), rt) } } }
        }
        if let InstanceKind::Item(d) = inst.def {
            if let Some(k) = cx.tcx.codegen_fn_attrs(d).link_section { if let Some(k) = k.as_str().strip_prefix("js:") { if k != "async" {
                if k == "await" && !self.f.is_async {
                    cx.tcx.dcx().span_err(si.span, "`.await` on a JS Promise works only directly inside a `#[js::async_fn]` function, not in a closure or helper it calls");
                }
                let v = crate::imports::intrinsic(self, k, inst, &a, dt)?;
                return self.store(dest, v);
            } } }
            if let Some(k) = overlay::is_overlay(cx.tcx, d) {
                // the slice iterator's next, whose element's pointer is wanted: the runtime's method giving the pointer
                if let (Some(m), true) = (crate::refaddr::iter_ptr_method(cx, inst), cx.ref_plan.as_ref().is_some_and(|p| p.rets.contains(&inst))) {
                    let t = self.tmp();
                    self.cur.push(S::Assign(E::Var(t), mcall(a[0].0.clone(), m, vec![])));
                    if let (true, Some(&side)) = (dest.projection.is_empty(), self.addr_of.get(&dest.local)) { self.cur.push(S::Assign(E::Var(side), E::Var(t))) }
                    return self.store(dest, ref_value(cx, E::Var(t), dt));
                }
                if let Some(v) = crate::shims::shim(self, k, inst, &a, dt, si)? {
                    // indexing that gives a reference to an element, whose pointer is wanted (refaddr.rs `place_overlay`):
                    // the element's place, as a pointer
                    if cx.ref_plan.as_ref().is_some_and(|p| p.rets.contains(&inst)) {
                        if let (true, Some(&side)) = (dest.projection.is_empty(), self.addr_of.get(&dest.local)) {
                            let p = place_ptr(&v).ok_or("an element's pointer: not a place (refaddr)")?;
                            self.cur.push(S::Assign(E::Var(side), p));
                        }
                    }
                    return self.store(dest, v)
                }
            }
        }
        // a callee that takes some reference to a plain value as its pointer (refaddr.rs plan): the argument's pointer
        let plan = cx.ref_plan.clone();
        if let Some(p) = &plan {
            let takes: FxHashSet<usize> = p.params.iter().filter(|x| x.0 == inst).map(|x| x.1).collect();
            self.ptr_args(&mut a, func, args, &takes)?;
        }
        let ret_ptr = plan.as_ref().is_some_and(|p| p.rets.contains(&inst));
        let mut es: Vec<E> = a.into_iter().filter(|(_, t)| !cx.void(*t)).map(|x| x.0).collect();
        if cx.tcx.is_foreign_item(inst.def_id()) {
            if let Some(d) = cx.tcx.codegen_fn_attrs(inst.def_id()).symbol_name { if let Some(d) = d.as_str().strip_prefix("js:") {
                let tys: Vec<Ty<'tcx>> = args.iter().map(|x| self.op_ty(&x.node)).filter(|t| !cx.void(*t)).collect();
                let v = crate::imports::call(self, d, es, &tys, dt)?;
                return match v { Some(v) => self.store(dest, v), None => Ok(()) };
            } }
            let n = cx.tcx.item_name(inst.def_id()).to_string();
            // the C math library, which std's float methods call (`f64::tan`, `powf`, `ln_1p`): JS's Math. std leaves the
            // precision of these unspecified; the f32 forms round the result to f32.
            if let Some(m) = libm(&n) {
                let e = if m.0 == "exp2" { bin("**", num(2), es[0].clone()) } else { E::Call(b(glob(&format!("Math.{}", m.0))), es) };
                return self.store(dest, if m.1 { E::Call(b(glob("Math.fround")), vec![e]) } else { e });
            }
            // getrandom's custom backend (`--cfg getrandom_backend="custom"`, which limonite sets): the browser's random bytes
            if n == "__getrandom_v03_custom" {
                self.cur.push(S::Expr(call("$fillRandom", es)));
                let ok = match cx.kind(dt) { Kind::EnumOpt { some, .. } if some.as_usize() != 0 => E::Null, Kind::EnumNum => cx.discr(dt, FIRST_VARIANT), Kind::EnumClass => cx.make_variant(dt, FIRST_VARIANT, vec![]), k => return Err(format!("getrandom result {k:?}")) };
                return self.store(dest, ok);
            }
            return self.store(dest, call(&n, es));
        }
        // checks that std makes only when its own preconditions are violated
        if cx.tcx.opt_item_name(inst.def_id()).is_some_and(|n| n.as_str() == "precondition_check") && cx.tcx.crate_name(inst.def_id().krate).as_str() == "core" { return Ok(()) }
        if inst.def.requires_caller_location(cx.tcx) { es.push(self.loc_str(si)) }
        let f = glob(&cx.fn_name(inst));
        // a JS async function returns its Promise even when the Rust type is `()`; `__promise` picks it up
        if cx.void(dt) && matches!(inst.def, InstanceKind::Item(d) if cx.tcx.codegen_fn_attrs(d).link_section.is_some_and(|s| s.as_str() == "js:async")) {
            let v = self.tmp(); self.cur.push(S::Assign(E::Var(v), E::Call(b(f), es))); self.promise = Some(v); return Ok(())
        }
        // a callee that returns a reference to a plain value as its pointer: the pointer beside the result, its value
        if ret_ptr { return self.ptr_result(E::Call(b(f), es), dest, dt) }
        self.store(dest, E::Call(b(f), es))
    }

    /// The pointer a reference to `q` keeps beside it: for a field, a `SubField` of its owner's pointer (rt.js), so that
    /// its address is its owner's plus the field's offset: the owner reached through a reference that keeps its pointer,
    /// an element, or a local
    fn side_ptr(&self, q: &Place<'tcx>, inner: Ty<'tcx>) -> R<E> {
        let cx = self.cx;
        let plain = |me: &Self| me.address(q, Ty::new_imm_ptr(cx.tcx, inner));
        let n = q.projection.iter().rposition(|e| !matches!(e, ProjectionElem::Field(..) | ProjectionElem::Downcast(..))).map_or(0, |i| i + 1);
        if n == q.projection.len() || !crate::refaddr::objects() { return plain(self) }
        // (a field holding an array, or a slot (`MaybeUninit<[T; N]>`): an array is its own pointer, with conversions of
        // its own, `$arrPtr`; such a field keeps the pointer it had)
        // (nor a zero-sized one, whose pointer is a made-up address, `ZstAddr`)
        if matches!(cx.kind(cx.peel(inner)), Kind::Arr(..)) || cx.is_slot(inner) || !cx.sized(inner) || cx.void(inner) { return plain(self) }
        let prefix = Place { local: q.local, projection: cx.tcx.mk_place_elems(&q.projection[..n]) };
        let mut owner = prefix.ty(&self.body.local_decls, cx.tcx).ty;
        if !cx.sized(owner) || cx.is_slot(owner) { return plain(self) }
        // the owner's pointer
        let mut p = match (&q.projection[..n], self.addr_of.get(&q.local)) {
            ([ProjectionElem::Deref], Some(&side)) => E::Var(side),
            _ => self.address(&prefix, Ty::new_imm_ptr(cx.tcx, owner))?,
        };
        let mut variant = None;
        for e in &q.projection[n..] {
            match e {
                ProjectionElem::Downcast(_, v) => variant = Some(*v),
                ProjectionElem::Field(i, t) => {
                    if cx.is_slot(owner) { return plain(self) }
                    let lay = match variant { Some(v) => cx.for_variant(owner, v), None => cx.layout(owner) };
                    let off = lay.fields.offset(i.as_usize()).bytes() as u32;
                    let size = cx.layout(owner).size.bytes() as u32;
                    p = match self.field(&Pl { e: E::Undef, ty: owner, variant }, *i, *t)? {
                        // a property of the owner's object
                        E::Mem(o, k) if *o == E::Undef && cx.ind(owner) => E::New("SubField".into(), vec![p, E::Str(k), num(off), num(size)]),
                        // the owner's value itself (an enum kept as its payload, a newtype as its field)
                        E::Undef => E::New("SameAt".into(), vec![p, num(off), num(size)]),
                        _ => return plain(self),
                    };
                    owner = *t; variant = None;
                }
                _ => unreachable!(),
            }
        }
        Ok(p)
    }
    /// The pointers beside a local aggregate's fields, for an assignment to it or to one of them
    fn field_ptrs(&mut self, p: &Place<'tcx>, r: &Rvalue<'tcx>) -> R<()> {
        let sides: Vec<(FieldIdx, V)> = self.field_side.iter().filter(|((l, _), _)| *l == p.local).map(|((_, k), v)| (*k, *v)).collect();
        if sides.is_empty() { return Ok(()) }
        let of = |me: &mut Self, o: &Operand<'tcx>| -> R<E> {
            match o {
                Operand::Copy(q) | Operand::Move(q) if q.projection.is_empty() => Ok(E::Var(*me.addr_of.get(&q.local).ok_or("a field's pointer: its local has none (refaddr)")?)),
                o @ Operand::Constant(_) => me.const_ptr(o),
                _ => Err("a field's pointer: not a local (refaddr)".into()),
            }
        };
        match (p.projection.as_slice(), r) {
            ([], Rvalue::Aggregate(_, ops)) => for (k, v) in sides { let e = of(self, &ops[k])?; self.cur.push(S::Assign(E::Var(v), e)) },
            ([], Rvalue::Use(Operand::Copy(q) | Operand::Move(q), _)) if q.projection.is_empty() => for (k, v) in sides {
                let src = *self.field_side.get(&(q.local, k)).ok_or("a field's pointer: the copied aggregate has none (refaddr)")?;
                self.cur.push(S::Assign(E::Var(v), E::Var(src)))
            },
            ([ProjectionElem::Field(k, _)], Rvalue::Use(o, _)) => if let Some((_, v)) = sides.iter().find(|(j, _)| j == k) { let e = of(self, o)?; self.cur.push(S::Assign(E::Var(*v), e)) },
            ([ProjectionElem::Field(..)], _) => {}
            _ => return Err("a field's pointer: an assignment that gives none (refaddr)".into()),
        }
        Ok(())
    }
    /// A group's forms in the plan (refaddr.rs `Group`): the parameters it takes as pointers, and whether it returns one
    fn group_forms(&self, g: Option<crate::refaddr::Group<'tcx>>) -> (FxHashSet<usize>, bool) {
        match (&self.cx.ref_plan, g) {
            (Some(p), Some(g)) => (p.gparams.iter().filter(|x| x.0 == g).map(|x| x.1).collect(), p.grets.contains(&g)),
            _ => (Default::default(), false),
        }
    }
    /// The arguments a callee takes as their pointers (refaddr.rs plan): each one's pointer, numbered as the callee's
    /// parameters (a `rust-call` call's tuple untupled, refaddr.rs `flat_args`)
    fn ptr_args(&mut self, a: &mut [(E, Ty<'tcx>)], func: &Operand<'tcx>, args: &[rustc_span::Spanned<Operand<'tcx>>], takes: &FxHashSet<usize>) -> R<()> {
        if takes.is_empty() { return Ok(()) }
        let flat = crate::refaddr::flat_args(self.cx, &self.body, &self.tuples, func, args);
        for (i, (_, x)) in flat.into_iter().enumerate() {
            if !takes.contains(&i) { continue }
            a[i].0 = match x {
                crate::refaddr::Src::Local(q) => E::Var(*self.addr_of.get(&q).ok_or("a pointer-form argument without its pointer (refaddr)")?),
                // (a constant: in place, or as the tuple's element)
                crate::refaddr::Src::Const => match &args.get(i).map(|x| &x.node) { Some(o @ Operand::Constant(_)) => self.const_ptr(o)?, _ => return Err("a pointer-form argument that is a constant in a tuple (refaddr)".into()) },
                crate::refaddr::Src::Other => return Err("a pointer-form argument that is not a local (refaddr)".into()),
            };
        }
        Ok(())
    }
    /// A call whose callee returns its pointer: the pointer beside the destination, and the value
    fn ptr_result(&mut self, c: E, dest: &Place<'tcx>, dt: Ty<'tcx>) -> R<()> {
        let t = self.tmp();
        self.cur.push(S::Assign(E::Var(t), c));
        if let (true, Some(&side)) = (dest.projection.is_empty(), self.addr_of.get(&dest.local)) { self.cur.push(S::Assign(E::Var(side), E::Var(t))) }
        self.store(dest, ref_value(self.cx, E::Var(t), dt))
    }

    fn assert_msg(&mut self, m: &AssertMessage<'tcx>, si: SourceInfo) -> R<E> {
        use AssertKind::*;
        let l = self.loc_str(si);
        let t = match m {
            BoundsCheck { len, index } => { let (n, i) = (self.op(len)?, self.op(index)?); return Ok(call("$oob", vec![i, n, l])) }
            Overflow(BinOp::Add, ..) => "attempt to add with overflow", Overflow(BinOp::Sub, ..) => "attempt to subtract with overflow", Overflow(BinOp::Mul, ..) => "attempt to multiply with overflow",
            Overflow(BinOp::Div, ..) => "attempt to divide with overflow", Overflow(BinOp::Rem, ..) => "attempt to calculate the remainder with overflow",
            Overflow(BinOp::Shr, ..) => "attempt to shift right with overflow", Overflow(BinOp::Shl, ..) => "attempt to shift left with overflow",
            OverflowNeg(_) => "attempt to negate with overflow", DivisionByZero(_) => "attempt to divide by zero", RemainderByZero(_) => "attempt to calculate the remainder with a divisor of zero",
            NullPointerDereference => "null pointer dereference occurred",
            // a coroutine polled again after it finished or panicked: std's message ("`async fn` resumed after completion")
            ResumedAfterReturn(_) | ResumedAfterPanic(_) | ResumedAfterDrop(_) => { let mut s = String::new(); let _ = m.fmt_assert_args(&mut s); return Ok(call("$panic", vec![E::Str(s.trim_matches('"').to_string()), l])) }
            _ => "internal check failed",
        };
        Ok(call("$panic", vec![E::Str(t.into()), l]))
    }

    fn term(&mut self, t: &Terminator<'tcx>) -> R<T> {
        let si = t.source_info;
        Ok(match &t.kind {
            TerminatorKind::Goto { target, .. } => T::Goto(target.as_usize()),
            TerminatorKind::Return => {
                let l = Local::from_u32(0);
                // (a pointer-form return, refaddr.rs plan: the pointer beside the value)
                if self.ptr_ret { return Ok(T::Return(Some(E::Var(*self.addr_of.get(&l).ok_or("a pointer-form return without its pointer (refaddr)")?)))) }
                T::Return(if self.cx.void(self.ty(l)) { None } else { Some(self.local(l)) })
            }
            TerminatorKind::Unreachable | TerminatorKind::UnwindResume | TerminatorKind::UnwindTerminate(_) | TerminatorKind::CoroutineDrop => T::Unreachable,
            TerminatorKind::SwitchInt { discr, targets } => {
                let t = self.op_ty(discr); let e = self.op(discr)?; let k = self.k(t);
                let other = targets.otherwise().as_usize();
                if k == Kind::Bool {
                    let f = targets.iter().find(|x| x.0 == 0).map(|x| x.1.as_usize());
                    let tr = targets.iter().find(|x| x.0 == 1).map(|x| x.1.as_usize());
                    return Ok(T::If(e, tr.unwrap_or(other), f.unwrap_or(other)));
                }
                let size = self.cx.layout(t).size;
                if let Some(et) = discr.place().and_then(|p| p.as_local()).and_then(|l| self.discr_of.get(&l).copied()) {
                    let cs = targets.iter().map(|(v, b)| {
                        let n = et.ty_adt_def().unwrap().discriminants(self.cx.tcx).find(|(_, d)| size.truncate(d.val) == v).map(|x| x.0);
                        (match n { Some(vi) => self.cx.discr(et, vi), None => E::Num(v as f64) }, b.as_usize())
                    }).collect();
                    // (a 64- or 128-bit discriminant is a BigInt, rvalue `Discriminant`; its values fit 32 bits, rep.rs)
                    let e = if matches!(k, Kind::Big(..)) { call("Number", vec![e]) } else { e };
                    return Ok(T::Switch(e, cs, Some(other)));
                }
                let cs = targets.iter().map(|(v, b)| (match &k {
                    Kind::Big(_, s) => E::Big(if *s { size.sign_extend(v).to_string() } else { v.to_string() }),
                    Kind::Num(_, true, _) => num(size.sign_extend(v) as i32),
                    _ => E::Num(v as f64),
                }, b.as_usize())).collect();
                T::Switch(e, cs, Some(other))
            }
            TerminatorKind::Drop { place, target, .. } => { self.drop_place(place)?; T::Goto(target.as_usize()) }
            TerminatorKind::Call { func, args, destination, target, fn_span, .. } => {
                self.do_call(func, args, destination, SourceInfo { span: *fn_span, ..si })?;
                match target { Some(t) => T::Goto(t.as_usize()), None => T::Unreachable }
            }
            TerminatorKind::Assert { msg, target, .. } if msg.is_optional_overflow_check() && !self.cx.tcx.sess.overflow_checks() => T::Goto(target.as_usize()),
            TerminatorKind::Assert { cond, expected, msg, target, .. } => {
                let c = match &**msg {
                    AssertKind::BoundsCheck { len, index } => bin(">=", self.op(index)?, self.op(len)?),
                    _ => { let c = self.op(cond)?; if *expected { not(c) } else { c } }
                };
                let m = self.assert_msg(msg, si)?;
                self.cur.push(S::Check(c, m));
                T::Goto(target.as_usize())
            }
            TerminatorKind::FalseEdge { real_target, .. } | TerminatorKind::FalseUnwind { real_target, .. } => T::Goto(real_target.as_usize()),
            k => return Err(format!("terminator {k:?}")),
        })
    }
}

/// `new Uint8Array(4).fill(x)`: x
fn fill_byte(e: &E) -> Option<E> { if let E::Call(g, a) = e { if let E::Mem(o, m) = &**g { if let E::New(c, k) = &**o { if m == "fill" && c == "Uint8Array" && k[0] == num(4) { return Some(a[0].clone()) } if m == "slice" { return None } } if m == "slice" { return fill_byte(o) } } } None }
pub enum Out { Text(String), Fun(Func) }
pub fn function<'tcx>(cx: &Cx<'tcx>, inst: Instance<'tcx>, name: &str) -> R<Out> {
    let tcx = cx.tcx;
    if let InstanceKind::Item(d) = inst.def { if let rustc_hir::def::DefKind::Ctor(..) = tcx.def_kind(d) {
        let sig = tcx.instantiate_bound_regions_with_erased(tcx.normalize_erasing_regions(cx.env, ty::Unnormalized::new_wip(tcx.erase_and_anonymize_regions(tcx.fn_sig(d).instantiate(tcx, inst.args).skip_norm_wip()))));
        let t = sig.output();
        let v = t.ty_adt_def().map(|a| if a.is_enum() { a.variant_index_with_ctor_id(d) } else { FIRST_VARIANT }).unwrap_or(FIRST_VARIANT);
        let ps: Vec<String> = sig.inputs().iter().enumerate().filter(|(_, t)| !cx.void(**t)).map(|(i, _)| format!("a{i}")).collect();
        let args: Vec<E> = ps.iter().map(|p| glob(p)).collect();
        // (a newtype around a zero-sized value, `Pending(PhantomData)`, takes no argument here); an enum kept as
        // null-or-payload: its other variant (`Ok` of `Result<(), E>`) is null
        let e = cx.variant_value(t, v, args).map_err(|e| format!("constructor: {e}"))?;
        let pr = tree::Pr { names: &|_| String::new(), cell: &|_| false };
        return Ok(Out::Text(format!("function {name}({}) {{\n  return {};\n}}\n", ps.join(", "), pr.e(&e))));
    } }
    if let InstanceKind::Item(d) = inst.def { if !tcx.is_mir_available(d) { return Err(format!("no MIR for {}", overlay::path(tcx, d))) } }
    let body = tcx.instance_mir(inst.def);
    let body: Body<'tcx> = inst.instantiate_mir_and_normalize_erasing_regions(tcx, cx.env, ty::EarlyBinder::bind(tcx, body.clone()));
    crate::rcfree::scan(cx, inst, &body);
    if body.local_decls.iter().any(|d| cx.type_id_writes(d.ty)) { cx.rc_facts.borrow_mut().type_id_written = true }
    let mut rdefs = crate::refaddr::defs(cx, &body);
    crate::refaddr::scan(cx, inst, &body, &rdefs);
    // what keeps a pointer beside it here: the plan's choice, else (the pass that finds the functions, or a program
    // with no plan) this function's own
    let (side_set, ptr_params, ptr_ret) = match &cx.ref_plan {
        Some(p) => (p.side.get(&inst).cloned().unwrap_or_default(), p.params.iter().filter(|x| x.0 == inst).map(|x| x.1).collect(), p.rets.contains(&inst)),
        None => (crate::refaddr::local_side(&rdefs), Default::default(), false),
    };
    let nl = body.local_decls.len();
    // JS_MIR=<part of a name>: print the MIR this backend is given for matching functions
    if std::env::var("JS_MIR").is_ok_and(|n| name.contains(n.as_str())) {
        eprintln!("== MIR of {name}");
        for (i, bl) in body.basic_blocks.iter_enumerated() { eprintln!("{i:?}:"); for st in &bl.statements { eprintln!("    {st:?}") } eprintln!("    {:?}", bl.terminator().kind) }
    }
    let tuples = std::mem::take(&mut rdefs.tuples);
    let raw_fields = std::mem::take(&mut rdefs.raw_fields);
    let field_set = cx.ref_plan.as_ref().and_then(|p| p.fields.get(&inst).cloned()).unwrap_or_default();
    let mut f = F { cx, body, side_set, ptr_params, ptr_ret, tuples, field_set, field_side: Default::default(), raw_fields, inplace: Default::default(), loc: vec![None; nl], split: Default::default(), bare: Default::default(), caller: None, discr_of: Default::default(), at: Location::START, dead_after: Default::default(), promise: None, cur: vec![], addr_of: Default::default(),
        f: Func { big_fields: Default::default(), tags: Default::default(), fields: Default::default(), name: name.into(), params: vec![], vars: vec![], blocks: vec![], comment: String::new(), is_async: matches!(inst.def, InstanceKind::Item(d) if tcx.codegen_fn_attrs(d).link_section.is_some_and(|s| s.as_str() == "js:async")) } };
    for l in 0..nl { let l = Local::from_usize(l); f.f.vars.push(VarInfo::default()); let t = f.ty(l); if let Kind::Unsupported(m) = cx.kind(t) { if cx.sized(t) { return Err(m) } } if !(cx.sized(t) && cx.void(t)) { f.loc[l.as_usize()] = Some(l.as_usize()) } if let Kind::Big(n, sg) = f.k(t) { f.f.vars[l.as_usize()].big = if sg { -(n as i16) } else { n as i16 } } if matches!(cx.kind(t), Kind::Slice(_)) { f.f.vars[l.as_usize()].slice = true } }
    // names from debug info
    for d in &f.body.var_debug_info {
        if let VarDebugInfoContents::Place(p) = &d.value {
            if d.composite.is_none() {
                let n = d.name.to_string();
                // names from macros and from inlined library code are only hints
                let mut weak = d.source_info.span.from_expansion();
                let mut sc = Some(d.source_info.scope);
                while let Some(x) = sc { let sd = &f.body.source_scopes[x]; if let Some((c, _)) = &sd.inlined { if !c.def_id().is_local() { weak = true } } sc = sd.parent_scope }
                if p.projection.is_empty() { let v = p.local.as_usize(); if f.f.vars[v].name.is_none() || (f.f.vars[v].weak && !weak) { f.f.vars[v].weak = weak; f.f.vars[v].name = Some(if n == "self" { "self".into() } else { clean(&n, 0) }) } }
            }
        }
    }
    analyze(&mut f);
    f.inplace = whole_in_place(&f);
    f.dead_after = dead_after(&f.body);
    // parameters
    let argc = f.body.arg_count;
    let mut entry: Vec<S> = vec![];
    for l in 1..=argc {
        let l = Local::from_usize(l);
        if f.body.spread_arg == Some(l) {
            let t = f.ty(l);
            let ty::Tuple(ts) = t.kind() else { return Err("spread".into()) };
            let mut parts = vec![];
            for x in ts.iter() { if !cx.void(x) { let v = f.tmp(); f.f.params.push(v); parts.push(E::Var(v)) } }
            let tys: Vec<Ty<'tcx>> = ts.iter().collect();
            let mut it = parts.into_iter();
            let ops: Vec<E> = tys.iter().map(|t| if cx.void(*t) { E::Undef } else { it.next().unwrap() }).collect();
            if let Some(v) = f.loc[l.as_usize()] { let e = f.aggregate(&AggregateKind::Tuple, ops, tys, t)?; entry.push(S::Assign(if f.f.vars[v].cell { mem(E::Var(v), "$v") } else { E::Var(v) }, e)) }
            continue;
        }
        if let Some(v) = f.loc[l.as_usize()] {
            // a reference to a plain value passed as its pointer (refaddr.rs plan): the pointer beside it, and its value
            if f.ptr_params.contains(&(l.as_usize() - 1)) {
                let p = f.tmp(); f.f.vars[p].name = f.f.vars[v].name.clone().map(|n| format!("{n}_p")); f.f.params.push(p);
                let opt = crate::refaddr::opt_ref(cx, f.ty(l));
                // (a parameter in pointer form only because its group's is, refaddr.rs `Group`, keeps no pointer: its value)
                let side = match f.addr_of.get(&l) { Some(&side) => side, None => p };
                entry.push(S::Assign(E::Var(side), call("$refPtr", vec![E::Var(p), E::Bool(opt)])));
                let val = ref_value(cx, E::Var(side), f.ty(l));
                entry.push(S::Assign(if f.f.vars[v].cell { mem(E::Var(v), "$v") } else { E::Var(v) }, val));
                continue;
            }
            if f.f.vars[v].cell { let p = f.tmp(); f.f.vars[p].name = f.f.vars[v].name.clone(); f.f.params.push(p); entry.push(S::Assign(mem(E::Var(v), "$v"), E::Var(p))) } else { f.f.params.push(v) }
        }
    }
    if inst.def.requires_caller_location(tcx) { let v = f.tmp(); f.f.vars[v].name = Some("caller".into()); f.f.params.push(v); f.caller = Some(v) }
    // A struct local written field by field and never as a whole (a clone shim for a tuple or closure, also once
    // inlined) needs its object before the first field write.
    {
        let (mut whole, mut parts) = (FxHashSet::default(), FxHashSet::default());
        for bl in f.body.basic_blocks.iter() {
            for st in &bl.statements { if let StatementKind::Assign(b) = &st.kind { if b.0.projection.is_empty() { whole.insert(b.0.local); } else if matches!(b.0.projection[0], ProjectionElem::Field(..)) { parts.insert(b.0.local); } } }
            if let TerminatorKind::Call { destination, .. } = &bl.terminator().kind { if destination.projection.is_empty() { whole.insert(destination.local); } else { parts.insert(destination.local); } }
        }
        let argc = f.body.arg_count;
        let mut need: Vec<Local> = parts.into_iter().filter(|l| !whole.contains(l) && (l.as_usize() == 0 || l.as_usize() > argc)).collect();
        need.sort();
        for l in need {
            let t = f.ty(l);
            if let (Some(v), Kind::Struct) = (f.loc[l.as_usize()], cx.kind(t)) { let e = f.blank(t); entry.push(S::Assign(E::Var(v), e)) }
        }
    }
    // (source maps) what a closure captured, by its Rust name: `draft` reads its captured value, as the debugger shows
    // variables by name (module.rs `debug_aliases` makes each a `const`, or drops it when the name is taken)
    if cx.source_map {
        let mut named: Vec<String> = vec![];
        for d in &f.body.var_debug_info {
            let VarDebugInfoContents::Place(p) = &d.value else { continue };
            if d.composite.is_some() || p.projection.is_empty() || !(1..=argc).contains(&p.local.as_usize()) || d.source_info.span.from_expansion() { continue }
            let n = clean(&d.name.to_string(), 0);
            if named.contains(&n) { continue }
            // (only a plain chain of property reads: nothing copied or called, so reading it early cannot fail or act)
            fn chain(e: &E) -> bool { match e { E::Var(_) | E::Glob(_) => true, E::Mem(o, _) => chain(o), _ => false } }
            // (the place itself, not a copy of what is there)
            if let Ok(e) = f.place(p).map(|pl| pl.e).or_else(|_| f.read(p, false)) {
                if !chain(&e) { continue }
                named.push(n.clone());
                entry.push(S::Expr(E::Inline(vec![Part::Lit(format!("/*@@alias {n}*/")), Part::Ex(e), Part::Lit("/*@@end*/".into())])));
            }
        }
    }
    let blocks = std::mem::take(&mut f.body.basic_blocks_mut().raw);
    for (bi, bl) in blocks.iter().enumerate() {
        f.cur = vec![];
        let r: R<T> = (|| {
            if bl.is_cleanup { return Ok(T::Unreachable) }
            // (source maps: where each Rust line starts in the block, once per line)
            let mut line = None;
            for (si, s) in bl.statements.iter().enumerate() { f.at = Location { block: BasicBlock::from_usize(bi), statement_index: si }; f.mark(s.source_info.span, &mut line); f.stmt(s)? }
            f.at = Location { block: BasicBlock::from_usize(bi), statement_index: bl.statements.len() };
            f.mark(bl.terminator().source_info.span, &mut line);
            f.term(bl.terminator())
        })();
        let t = match r { Ok(t) => t, Err(m) => {
            let place = overlay::path(tcx, inst.def_id());
            cx.zombies.borrow_mut().push(format!("{m} (in {place})"));
            // (where: the statement or terminator it was at, or the call in the program's code it was inlined into)
            let body = &f.body;
            let si = body.basic_blocks.get(f.at.block).map(|b| b.statements.get(f.at.statement_index).map_or(b.terminator().source_info, |st| st.source_info));
            let mut at = si.map(|s| s.span).filter(|s| crate::warn::user_span(tcx, *s).is_some());
            let mut scope = si.map(|s| s.scope);
            while at.is_none() { let Some(sc) = scope else { break }; let d = &body.source_scopes[sc]; if let Some((_, c)) = d.inlined { if crate::warn::user_span(tcx, c).is_some() { at = Some(c) } } scope = d.inlined_parent_scope.or(d.parent_scope); }
            cx.warn_user(at.unwrap_or_else(|| tcx.def_span(inst.def_id())), format!("limonite: not supported in the JS output yet: {m}; this code throws if it runs"));
            f.cur.push(S::Expr(call("$unsupported", vec![E::Str(m)]))); T::Unreachable } };
        let s = std::mem::take(&mut f.cur);
        f.f.blocks.push(Blk { s, t });
    }
    // parameters assigned at entry; a loop back to block 0 must not repeat that
    if !entry.is_empty() { f.f.blocks[0].s.splice(0..0, entry); }
    if cx.discover { return Ok(Out::Text(String::new())) }
    // class layouts, so that local objects can be split into variables
    f.f.fields.insert("Cell".into(), vec!["$v".into()]);
    f.f.fields.insert("Slice".into(), vec!["b".into(), "o".into(), "len".into()]);
    let cs: Vec<(Ty<'tcx>, String)> = cx.classes.borrow().iter().filter(|(t, _)| cx.kind(**t) == Kind::Struct).map(|(t, c)| (*t, c.name.clone())).collect();
    for (t, n) in cs { let fs = cx.fields(t, FIRST_VARIANT).into_iter().filter(|x| !cx.void(x.1)).map(|x| x.0).collect(); f.f.fields.insert(n, fs); }
    let cs: Vec<(Ty<'tcx>, Class)> = cx.classes.borrow().iter().filter(|(t, _)| cx.kind(**t) == Kind::EnumClass).map(|(t, c)| (*t, c.clone())).collect();
    for (t, c) in cs { for v in c.variants { let k = format!("{}.{}", c.name, t.ty_adt_def().unwrap().variant(v).name); f.f.fields.insert(k.clone(), cx.fields(t, v).into_iter().filter(|x| !cx.void(x.1)).map(|x| x.0).collect()); f.f.tags.insert(k, cx.discr(t, v)); } }
    optimize(&mut f.f);
    Ok(Out::Fun(f.f))
}

/// Aggregate locals that a raw pointer is made to or into (`&raw mut v`, `&raw mut v.b[1]`) and that are never moved out
/// whole. Natively, assigning the whole local writes its memory, which the pointer sees; here the local's object is
/// written in place (`$set`) rather than replaced, once it has one. (Not for one moved out: a move shares the object,
/// which an in-place write would change under the new owner. A safe reference can't outlive an assignment to its local.)
fn whole_in_place<'tcx>(f: &F<'_, 'tcx>) -> FxHashSet<Local> {
    use mir::visit::Visitor;
    let cx = f.cx;
    struct V<'a, 'tcx> { body: &'a Body<'tcx>, cx: &'a Cx<'tcx>, raw: FxHashSet<Local>, moved: FxHashSet<Local> }
    impl<'a, 'tcx> Visitor<'tcx> for V<'a, 'tcx> {
        fn visit_rvalue(&mut self, r: &Rvalue<'tcx>, l: Location) {
            if let Rvalue::RawPtr(_, q) = r { if !q.projection.iter().any(|e| matches!(e, ProjectionElem::Deref)) { self.raw.insert(q.local); } }
            self.super_rvalue(r, l)
        }
        fn visit_operand(&mut self, o: &Operand<'tcx>, l: Location) {
            match o {
                Operand::Move(p) if p.projection.is_empty() => { self.moved.insert(p.local); }
                Operand::Copy(p) if p.projection.is_empty() && !self.cx.copyable(self.body.local_decls[p.local].ty) => { self.moved.insert(p.local); }
                _ => {}
            }
            self.super_operand(o, l)
        }
    }
    let mut v = V { body: &f.body, cx, raw: Default::default(), moved: Default::default() };
    v.visit_body(&f.body);
    v.raw.into_iter().filter(|l| !v.moved.contains(l) && l.as_usize() > f.body.arg_count && { let t = f.body.local_decls[*l].ty; cx.sized(t) && cx.ind(t) && !cx.is_slot(t) && !cx.void(t) }).collect()
}

/// Which locals need a cell, which overflow pairs can be split, which raw pointers are plain objects.
fn analyze<'tcx>(f: &mut F<'_, 'tcx>) {
    let cx = f.cx;
    let body = f.body.clone();
    let mut pair_ok: FxHashSet<Local> = Default::default();
    for (l, d) in body.local_decls.iter_enumerated() {
        if let ty::Tuple(ts) = d.ty.kind() { if ts.len() == 2 && ts[1].is_bool() && matches!(f.k(ts[0]), Kind::Num(..) | Kind::Big(..)) && l.as_usize() > body.arg_count { pair_ok.insert(l); } }
    }
    struct Vis<'x, 'a, 'tcx> { f: &'x F<'a, 'tcx>, body: &'x Body<'tcx>, cells: FxHashSet<Local>, pair_bad: FxHashSet<Local>, raw_defs: FxHashMap<Local, bool>, sided: &'x FxHashSet<Local> }
    impl<'x, 'a, 'tcx> Vis<'x, 'a, 'tcx> {
        fn borrowed(&mut self, p: &Place<'tcx>, target: Ty<'tcx>) {
            let cx = self.f.cx;
            if p.projection.iter().any(|e| matches!(e, ProjectionElem::Deref)) { return }
            if matches!(cx.kind(target), Kind::Void | Kind::RefVal(_)) { return }
            let pt = p.ty(&self.body.local_decls, cx.tcx).ty;
            // (an object is its own pointer; but a slot, `MaybeUninit<String>`, may have no object yet when a pointer to
            // it is written through, `ptr::swap`'s temporary: it lives in a cell too)
            // (not a slot of an array, `MaybeUninit<[T; N]>`: an array is its own pointer, with conversions of its own, and
            // sorts slice their scratch space and write_bytes fills it)
            if !cx.sized(pt) || cx.void(pt) || cx.ind(pt) && !(cx.is_slot(pt) && p.projection.is_empty() && !matches!(cx.kind(cx.peel(pt)), Kind::Arr(..))) { return }
            // walk: if any step goes through an object, that object is the container
            let mut t = self.f.ty(p.local); let mut v = None;
            for e in p.projection.iter() {
                let k = cx.kind(t);
                match e {
                    ProjectionElem::Downcast(_, x) => { v = Some(x); continue }
                    // (an Err's value is in its `$Err` object)
                    ProjectionElem::Field(_, ft) => { if matches!(k, Kind::Struct | Kind::EnumClass | Kind::Vec(_) | Kind::SliceIter(_)) || matches!(k, Kind::EnumErr { ok, .. } if v.is_some_and(|x| x != ok)) { return } t = ft; v = None }
                    ProjectionElem::Index(_) | ProjectionElem::ConstantIndex { .. } => return,
                    _ => {}
                }
            }
            let _ = v;
            self.cells.insert(p.local);
        }
    }
    impl<'x, 'a, 'tcx> mir::visit::Visitor<'tcx> for Vis<'x, 'a, 'tcx> {
        fn visit_assign(&mut self, p: &Place<'tcx>, r: &Rvalue<'tcx>, l: Location) {
            let dt = p.ty(&self.body.local_decls, self.f.cx.tcx).ty;
            // (a reference that keeps its pointer beside it, `side_pointers`, points at its place, which must then be a
            // cell for the pointer to be that place's: seen here as the raw pointer it is)
            let dt = if p.projection.is_empty() && self.sided.contains(&p.local) { dt.builtin_deref(true).map_or(dt, |i| Ty::new_imm_ptr(self.f.cx.tcx, i)) } else { dt };
            match r { Rvalue::Ref(_, _, q) | Rvalue::RawPtr(_, q) => self.borrowed(q, dt), _ => {} }
            if p.projection.is_empty() {
                let cx = self.f.cx;
                if let Kind::Raw(i) = cx.kind(dt) {
                    let bare = cx.ind(i) && !cx.is_slot(i) && match r {
                        Rvalue::Cast(CastKind::BoxDerefTransmute, ..) => true,
                        Rvalue::RawPtr(_, q) => {
                            match q.projection.split_last() { Some((ProjectionElem::Deref, rest)) => matches!(cx.kind(Place { local: q.local, projection: cx.tcx.mk_place_elems(rest) }.ty(&self.body.local_decls, cx.tcx).ty), Kind::Ref(_)),
                                Some((ProjectionElem::Index(_) | ProjectionElem::ConstantIndex { .. }, _)) => false, _ => true }
                        }
                        Rvalue::Cast(CastKind::PtrToPtr | CastKind::Transmute, o, _) => match cx.kind(o.ty(&self.body.local_decls, cx.tcx)) { Kind::Ref(j) => i == j, _ => false },
                        _ => false,
                    };
                    let e = self.raw_defs.entry(p.local).or_insert(true); *e &= bare;
                }
                let whole_ok = matches!(r, Rvalue::BinaryOp(BinOp::AddWithOverflow | BinOp::SubWithOverflow | BinOp::MulWithOverflow, _));
                if !whole_ok { self.pair_bad.insert(p.local); }
            }
            self.super_assign(p, r, l);
        }
        fn visit_terminator(&mut self, t: &Terminator<'tcx>, l: Location) {
            if let TerminatorKind::Call { destination, .. } = &t.kind { if destination.projection.is_empty() { self.pair_bad.insert(destination.local); self.raw_defs.insert(destination.local, false); } }
            self.super_terminator(t, l);
        }
        fn visit_place(&mut self, p: &Place<'tcx>, c: mir::visit::PlaceContext, l: Location) {
            let _ = l;
            let whole = p.projection.is_empty();
            if whole && !matches!(c, mir::visit::PlaceContext::NonUse(_)) && !matches!(c, mir::visit::PlaceContext::MutatingUse(mir::visit::MutatingUseContext::Store)) { self.pair_bad.insert(p.local); }
            if !whole && !(p.projection.len() == 1 && matches!(p.projection[0], ProjectionElem::Field(..)) && c.is_use() && !c.is_borrow() && !c.is_address_of()) { self.pair_bad.insert(p.local); }
        }
    }
    use mir::visit::Visitor;
    let sided = f.side_set.clone();
    let mut v = Vis { f, body: &body, cells: Default::default(), pair_bad: Default::default(), raw_defs: Default::default(), sided: &sided };
    v.visit_body(&body);
    let (cells, bad, raw) = (v.cells, v.pair_bad, v.raw_defs);
    for l in cells { if let Some(x) = f.loc[l.as_usize()] { f.f.vars[x].cell = true } }
    for l in pair_ok { if !bad.contains(&l) && l.as_usize() != 0 { let (x, y) = (f.tmp(), f.tmp()); f.split.insert(l, (x, y)); } }
    for (l, ok) in raw { if ok && l.as_usize() > body.arg_count && !f.raw_fields.contains(&l) { f.bare.insert(l); } }
    for l in sided { if f.loc[l.as_usize()].is_some() { let v = f.tmp(); f.addr_of.insert(l, v); } }
    for k in f.field_set.clone() { let v = f.tmp(); f.field_side.insert(k, v); }
    let _ = cx;
}
/// The pointer to a place a shim gave as a reference's value (`s.b[i]`; for `get`, `i < len ? s.b[i] : null`)
fn place_ptr(e: &E) -> Option<E> {
    match e {
        E::Idx(..) | E::Mem(..) => Some(E::Ref(b(e.clone()))),
        // (an element with where it sits recorded, docs/STORED.md: that element's place)
        E::Call(g, a) if **g == glob("$slot") && a.len() == 2 => Some(E::Ref(b(E::Idx(b(a[0].clone()), b(a[1].clone()))))),
        E::Cond(c, x, y) => Some(E::Cond(c.clone(), b(place_ptr(x)?), b(place_ptr(y)?))),
        E::Null => Some(E::Null),
        _ => None,
    }
}
/// The value a reference to a plain value has, from its pointer (an Option's: null, or the value)
/// A reference to a plain value of type `t` (or an `Option` of one), from its pointer (null for `None`)
fn ref_value<'tcx>(cx: &Cx<'tcx>, p: E, t: Ty<'tcx>) -> E {
    match cx.kind(t) {
        Kind::EnumOpt { ty, .. } => E::Cond(b(bin("===", p.clone(), E::Null)), b(E::Null), b(ref_value(cx, p, ty))),
        // (an Option whose value may itself be null, `Option<&Option<u32>>`: a class, `None` and `Some` of the value)
        Kind::EnumClass => { let inner = t.walk().nth(1).and_then(|g| g.as_type()).unwrap_or(t); E::Cond(b(bin("===", p.clone(), E::Null)), b(cx.make_variant(t, VariantIdx::from_usize(0), vec![])), b(cx.make_variant(t, VariantIdx::from_usize(1), vec![ref_value(cx, p, inner)]))) }
        // (a reference to an array: an array is its own pointer, rt.js `$arr`)
        Kind::Ref(i) if matches!(cx.kind(cx.peel(i)), Kind::Arr(..)) => call("$arr", vec![p]),
        // (an object of a type whose addresses the program uses: where it sits recorded, as every route to a reference
        // must, or the object's address would change once another records it; docs/STORED.md)
        Kind::Ref(i) if cx.ind(i) && !cx.is_slot(i) && cx.addressed(i) && matches!(t.kind(), ty::Ref(_, _, m) if !m.is_mut()) => call("$slotted", vec![p.clone(), mem(p, "$v")]),
        _ => mem(p, "$v"),
    }
}
/// For each whole local read at a location: is it unused afterwards (and never borrowed)?
fn dead_after<'tcx>(body: &Body<'tcx>) -> FxHashSet<(Location, Local)> {
    use mir::visit::{MutatingUseContext as M, NonUseContext, PlaceContext as C, Visitor};
    #[derive(Default)]
    struct Uses { out: Vec<(Local, bool)>, borrowed: FxHashSet<Local> } // (local, is a whole write)
    impl<'tcx> Visitor<'tcx> for Uses {
        fn visit_place(&mut self, p: &Place<'tcx>, c: C, l: Location) {
            let whole = p.projection.is_empty();
            match c {
                C::NonUse(NonUseContext::StorageDead | NonUseContext::StorageLive) if whole => self.out.push((p.local, true)),
                C::NonUse(_) => {}
                C::MutatingUse(M::Store | M::Call) if whole => self.out.push((p.local, true)),
                _ => { if (c.is_borrow() || c.is_address_of()) && !p.is_indirect() { self.borrowed.insert(p.local); } self.out.push((p.local, false)) }
            }
            for e in p.projection.iter() { if let ProjectionElem::Index(i) = e { self.out.push((i, false)) } }
            let _ = l;
        }
        fn visit_local(&mut self, x: Local, c: C, _: Location) { if !c.is_storage_marker() { self.out.push((x, false)) } }
    }
    let n = body.local_decls.len();
    let nb = body.basic_blocks.len();
    let mut uses: Vec<Vec<Vec<(Local, bool)>>> = vec![];
    let mut borrowed: FxHashSet<Local> = Default::default();
    for (b, bl) in body.basic_blocks.iter_enumerated() {
        let mut v = vec![];
        for (i, s) in bl.statements.iter().enumerate() { let mut u = Uses::default(); u.visit_statement(s, Location { block: b, statement_index: i }); borrowed.extend(u.borrowed); v.push(u.out) }
        let mut u = Uses::default(); u.visit_terminator(bl.terminator(), Location { block: b, statement_index: bl.statements.len() }); borrowed.extend(u.borrowed); v.push(u.out);
        uses.push(v);
    }
    // (liveness backwards to a fixed point: bit sets, and a worklist of the blocks whose successors changed. A test
    // function made of many macro expansions has thousands of blocks and locals: num-bigint's bigint_scalar took
    // 216 s here with a bool per local, every block every pass, 3.9 s to compile natively)
    use rustc_index::bit_set::DenseBitSet;
    let mut live_in: Vec<DenseBitSet<Local>> = vec![DenseBitSet::new_empty(n); nb];
    let step = |live: &mut DenseBitSet<Local>, u: &Vec<(Local, bool)>| { for (l, w) in u { if *w { live.remove(*l); } } for (l, w) in u { if !*w { live.insert(*l); } } };
    let out_of = |b: usize, live_in: &Vec<DenseBitSet<Local>>| {
        let t = body.basic_blocks[BasicBlock::from_usize(b)].terminator();
        let mut o = DenseBitSet::new_empty(n);
        for s in t.successors() { o.union(&live_in[s.as_usize()]); }
        if matches!(t.kind, TerminatorKind::Return) { o.insert(Local::from_usize(0)); }
        o
    };
    let preds = body.basic_blocks.predecessors();
    // (the last block first, as the passes went before: popped from the end)
    let mut work: Vec<usize> = (0..nb).collect();
    let mut queued = vec![true; nb];
    while let Some(b) = work.pop() {
        queued[b] = false;
        let mut l = out_of(b, &live_in);
        for u in uses[b].iter().rev() { step(&mut l, u) }
        if l != live_in[b] {
            live_in[b] = l;
            for p in &preds[BasicBlock::from_usize(b)] { let p = p.as_usize(); if !queued[p] { queued[p] = true; work.push(p) } }
        }
    }
    let mut res = FxHashSet::default();
    for b in 0..nb {
        let mut l = out_of(b, &live_in);
        for (i, u) in uses[b].iter().enumerate().rev() {
            for (x, w) in u { if !*w && !l.contains(*x) && !borrowed.contains(x) && u.iter().filter(|y| y.0 == *x && !y.1).count() == 1 { res.insert((Location { block: BasicBlock::from_usize(b), statement_index: i }, *x)); } }
            step(&mut l, u);
        }
    }
    res
}
pub const _SP: Span = DUMMY_SP;

/// `x instanceof $Err`: an `Err` of a `Result` kept as `Kind::EnumErr`
pub fn is_err(e: E) -> E { call("$isErr", vec![e]) }
/// An expression that makes a new value each time and does nothing else: `new C(undefined, 0)`, `[new C(), 1]`
fn fresh(e: &E) -> bool {
    let part = |x: &E| x.is_lit() || matches!(x, E::Undef | E::Null) || fresh(x);
    match e { E::New(c, a) => c != "Cell" && a.iter().all(part), E::Arr(a) => a.iter().all(part), _ => false }
}
