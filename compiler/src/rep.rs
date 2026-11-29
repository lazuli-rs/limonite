//! How each Rust type is represented in JavaScript.
use crate::cg::Cx;
use crate::overlay;
use rustc_abi::{FIRST_VARIANT, FieldIdx, VariantIdx};
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, Ty, TyCtxt};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind<'tcx> {
    Void,
    Bool,
    /// bits, signed, is_float
    Num(u8, bool, bool),
    /// bits, signed
    Big(u8, bool),
    /// `&T` where T is immutable and held in a plain JS value: the value itself
    RefVal(Ty<'tcx>),
    /// reference or Box to a sized type: the object itself for aggregates, otherwise something with `$v`
    Ref(Ty<'tcx>),
    /// raw pointer: may be an object, an element pointer, an address, or null
    Raw(Ty<'tcx>),
    Slice(Ty<'tcx>),
    Dyn,
    Fn,
    Struct,
    /// a struct with one field that holds a value: that field
    New(FieldIdx, Ty<'tcx>),
    Arr(Ty<'tcx>, u64),
    EnumNum,
    /// payload | null
    EnumOpt { some: VariantIdx, field: FieldIdx, ty: Ty<'tcx> },
    /// `Result<T, E>` whose `Ok` value can never be a `$Err`: `Ok(v)` is `v` itself, `Err(e)` is `new $Err(e)` (rt.js),
    /// told apart with `instanceof $Err`. `ok` is the plain variant; the other one's value is the `$Err`'s field `e`.
    EnumErr { ok: VariantIdx, okf: FieldIdx, okty: Ty<'tcx>, errf: FieldIdx, errty: Ty<'tcx> },
    /// An enum whose variants JS tells apart by the value alone (`Arm`s, in the order they are tested; the last is
    /// what is left): a variant with a value is that value, one without is null or its discriminant number.
    EnumAny(std::vec::Vec<Arm<'tcx>>),
    EnumClass,
    Vec(Ty<'tcx>),
    SliceIter(Ty<'tcx>),
    /// fmt::Arguments: a JS string
    Args,
    /// fmt::rt::Argument
    Arg,
    Unsupported(String),
}
use Kind::*;

/// One variant of a `Kind::EnumAny`: its value (the one field that holds anything), or none, and what JS values it
/// can be (`Cat`). The variants' sets never meet.
#[derive(Clone, Debug, PartialEq)]
pub struct Arm<'tcx> { pub v: VariantIdx, pub field: Option<(FieldIdx, Ty<'tcx>)>, pub cats: u8 }

/// The JS values a Rust value can be, as bits, for telling `EnumAny` variants apart. A kind not listed may be anything
/// (a raw pointer may hold any JS value, `port::js::Js`), so an enum holding one is not an `EnumAny`.
pub mod cat {
    pub const NULL: u8 = 1;
    pub const BOOL: u8 = 2;
    pub const NUM: u8 = 4;
    pub const BIG: u8 = 8;
    /// a trait object: a `Dyn` (rt.js), or the function calling a `dyn Fn` (`$fnDyn`)
    pub const DYN: u8 = 16;
    /// any other object (never a function or a `Dyn`): a class instance, an array, a pointer object
    pub const OBJ: u8 = 32;
}

impl<'tcx> Kind<'tcx> {
    /// Has JS identity, so a reference to it is the object itself.
    pub fn indirect(&self) -> bool { matches!(self, Struct | Arr(..) | EnumClass | Vec(_) | SliceIter(_)) }
}

fn is_path(tcx: TyCtxt<'_>, d: DefId, name: &str) -> bool { tcx.opt_item_name(d).is_some_and(|n| name.ends_with(n.as_str())) && overlay::path(tcx, d) == name }

impl<'tcx> Cx<'tcx> {
    pub fn kind(&self, t: Ty<'tcx>) -> Kind<'tcx> {
        if let Some(k) = self.kinds.borrow().get(&t) { return k.clone() }
        // a `Result` asked about while deciding its own kind: the class, which it will then be (err_kind)
        let again = { let mut d = self.deciding.borrow_mut(); match d.iter_mut().find(|x| x.0 == t) { Some(x) => { x.1 = true; true } None => false } };
        if again { return EnumClass }
        let k = self.kind_new(t);
        self.kinds.borrow_mut().insert(t, k.clone());
        k
    }
    pub fn layout(&self, t: Ty<'tcx>) -> ty::layout::TyAndLayout<'tcx> {
        self.tcx.layout_of(self.env.as_query_input(t)).unwrap_or_else(|e| panic!("layout of {t}: {e:?}"))
    }
    /// Nothing needs to be stored. Decided from the layout, so it never recurses through a pointer.
    pub fn void(&self, t: Ty<'tcx>) -> bool {
        if let Some(v) = self.voids.borrow().get(&t) { return *v }
        // assumed while looking through recursive types
        self.voids.borrow_mut().insert(t, false);
        let z = |t: Ty<'tcx>| self.sized(t) && self.layout(t).is_zst() && !matches!(t.kind(), ty::Array(..));
        let v = match t.kind() {
            ty::Never | ty::FnDef(..) => true,
            ty::Ref(_, i, _) => self.sized(*i) && self.void(*i),
            ty::Adt(a, args) if a.is_box() => { let i = args.types().next().unwrap(); self.sized(i) && self.void(i) }
            ty::Adt(a, _) if a.is_enum() => z(t) || (a.variants().len() == 1 && self.fields(t, FIRST_VARIANT).iter().all(|f| self.void(f.1))),
            ty::Adt(..) | ty::Tuple(_) | ty::Closure(..) | ty::CoroutineClosure(..) => z(t) || (self.sized(t) && self.fields(t, FIRST_VARIANT).iter().all(|f| self.void(f.1))),
            _ => false,
        };
        self.voids.borrow_mut().insert(t, v);
        v
    }
    pub fn sized(&self, t: Ty<'tcx>) -> bool { t.is_sized(self.tcx, self.env) }
    /// The element size an address passes the runtime for a pointer to `t` (rt.js `strideOf`): none for a type-erased
    /// view (`*const u8`, `*const ()`, `c_void`), which may point into an array of anything, nor for a zero-sized `t`
    pub fn addr_size(&self, t: Ty<'tcx>) -> Option<u32> {
        if !self.sized(t) || matches!(t.kind(), ty::Uint(ty::UintTy::U8) | ty::Int(ty::IntTy::I8)) { return None }
        if let ty::Adt(a, _) = t.kind() { if self.tcx.item_name(a.did()).as_str() == "c_void" { return None } }
        let n = self.layout(t).size.bytes();
        (n > 0 && n <= u32::MAX as u64).then_some(n as u32)
    }
    pub fn copyable(&self, t: Ty<'tcx>) -> bool { self.tcx.type_is_copy_modulo_regions(self.env, t) }
    pub fn field_ty(&self, f: &ty::FieldDef, args: ty::GenericArgs<'tcx>) -> Ty<'tcx> {
        self.tcx.normalize_erasing_regions(self.env, f.ty(self.tcx, args))
    }
    /// (name, type) of each field of a struct-like type or an enum variant.
    pub fn fields(&self, t: Ty<'tcx>, v: VariantIdx) -> std::vec::Vec<(String, Ty<'tcx>)> {
        match t.kind() {
            ty::Adt(a, args) => a.variant(v).fields.iter().map(|f| { let n = f.name.to_string(); (if n.as_bytes()[0].is_ascii_digit() { format!("_{n}") } else { n }, self.field_ty(f, *args)) }).collect(),
            ty::Tuple(ts) => ts.iter().enumerate().map(|(i, t)| (format!("_{i}"), t)).collect(),
            ty::Closure(d, args) => {
                let names = self.tcx.closure_saved_names_of_captured_variables(*d);
                args.as_closure().upvar_tys().iter().enumerate().map(|(i, t)| {
                    let n = names.get(FieldIdx::from_usize(i)).map(|s| s.to_string()).unwrap_or_default();
                    (ident(clean(n.strip_prefix("_ref__").unwrap_or(&n), i)), t)
                }).collect()
            }
            ty::CoroutineClosure(d, args) => {
                let names = self.tcx.closure_saved_names_of_captured_variables(*d);
                args.as_coroutine_closure().upvar_tys().iter().enumerate().map(|(i, t)| {
                    let n = names.get(FieldIdx::from_usize(i)).map(|s| s.to_string()).unwrap_or_default();
                    (ident(clean(n.strip_prefix("_ref__").unwrap_or(&n), i)), t)
                }).collect()
            }
            // the locals saved in one state of a coroutine (its upvars are `coro_upvars`)
            ty::Coroutine(d, args) => {
                let Ok(lay) = self.tcx.coroutine_layout(*d, *args) else { return vec![] };
                let Some(locals) = lay.variant_fields.get(v) else { return vec![] };
                let names = self.coro_names(t);
                locals.iter().map(|k| {
                    let ft = ty::EarlyBinder::bind(self.tcx, lay.field_tys[*k].ty).instantiate(self.tcx, *args).skip_norm_wip();
                    (names[k.as_usize()].clone(), self.tcx.normalize_erasing_regions(self.env, ty::Unnormalized::new_wip(ft)))
                }).collect()
            }
            _ => vec![],
        }
    }
    /// The values a coroutine was made from: the async fn's arguments, or what the async block captures.
    pub fn coro_upvars(&self, t: Ty<'tcx>) -> std::vec::Vec<(String, Ty<'tcx>)> {
        let ty::Coroutine(d, args) = t.kind() else { return vec![] };
        let names = self.tcx.closure_saved_names_of_captured_variables(*d);
        args.as_coroutine().upvar_tys().iter().enumerate().map(|(i, ut)| {
            let n = names.get(FieldIdx::from_usize(i)).map(|s| s.to_string()).unwrap_or_default();
            (ident(clean(n.strip_prefix("_ref__").unwrap_or(&n), i)), ut)
        }).collect()
    }
    /// A name for each saved local of a coroutine: the Rust variable's when there is one and it is not taken
    pub fn coro_names(&self, t: Ty<'tcx>) -> std::vec::Vec<String> {
        let ty::Coroutine(d, args) = t.kind() else { return vec![] };
        let Ok(lay) = self.tcx.coroutine_layout(*d, *args) else { return vec![] };
        let mut used: std::vec::Vec<String> = self.coro_upvars(t).into_iter().map(|u| u.0).collect();
        used.push("$tag".into());
        let mut out = vec![];
        for (k, f) in lay.field_tys.iter_enumerated() {
            let base = f.debuginfo_name.map(|s| clean(&s.to_string(), k.as_usize())).filter(|s| !s.is_empty() && !s.as_bytes()[0].is_ascii_digit()).unwrap_or_else(|| format!("s{}", k.as_usize()));
            let name = if used.contains(&base) { format!("{base}${}", k.as_usize()) } else { base };
            used.push(name.clone());
            out.push(name);
        }
        out
    }
    pub fn nullish(&self, t: Ty<'tcx>) -> bool {
        match self.kind(t) {
            Void | EnumOpt { .. } => true,
            // null when its Ok value is
            EnumErr { okty, .. } => self.nullish(okty),
            EnumAny(arms) => arms.iter().any(|a| a.cats & cat::NULL != 0),
            RefVal(t) | New(_, t) if !self.is_nonnull(t) && !matches!(t.kind(), ty::Adt(a, _) if self.nn_adt(a.did())) => self.nullish(t) && !matches!(t.kind(), ty::Pat(..)),
            Raw(_) => !matches!(t.kind(), ty::Pat(..)),
            _ => false,
        }
    }
    fn nn_adt(&self, d: DefId) -> bool { is_path(self.tcx, d, "core::ptr::non_null::NonNull") || is_path(self.tcx, d, "core::ptr::unique::Unique") }
    fn is_nonnull(&self, t: Ty<'tcx>) -> bool { match t.kind() { ty::Adt(a, _) => self.nn_adt(a.did()) || a.is_box(), ty::Pat(b, _) => b.is_raw_ptr(), _ => false } }

    fn ptr_kind(&self, inner: Ty<'tcx>, mode: u8) -> Kind<'tcx> {
        // mode 0: &T, 1: &mut T or Box<T>, 2: raw
        let tail = self.tcx.struct_tail_for_codegen(inner, self.env);
        match tail.kind() {
            ty::Slice(e) => if self.newtype_tail(inner) { Slice(*e) } else if mode == 2 { Raw(inner) } else { Ref(inner) },
            ty::Str => if self.newtype_tail(inner) { Slice(self.tcx.types.u8) } else if mode == 2 { Raw(inner) } else { Ref(inner) },
            ty::Dynamic(..) => Dyn,
            _ if mode == 2 => Raw(inner),
            _ => {
                if self.void(Ty::new_imm_ref(self.tcx, self.tcx.lifetimes.re_erased, inner)) { return Void }
                if mode == 1 { return Ref(inner) }
                let k = self.kind(inner);
                let _ = k;
                if mode == 0 && !self.ind(inner) && !self.is_slot(inner) && inner.is_freeze(self.tcx, self.env) { return RefVal(inner) }
                Ref(inner)
            }
        }
    }
    /// Is an unsized struct just a wrapper around its tail?
    pub fn newtype_tail(&self, t: Ty<'tcx>) -> bool {
        match t.kind() {
            ty::Slice(_) | ty::Str | ty::Dynamic(..) => true,
            ty::Adt(a, args) if a.is_struct() => {
                let fs = &a.non_enum_variant().fields; let n = fs.len();
                n > 0 && fs.iter().take(n - 1).all(|f| self.void(self.field_ty(f, *args))) && self.newtype_tail(self.field_ty(fs.iter().last().unwrap(), *args))
            }
            _ => false,
        }
    }
    /// MaybeUninit somewhere at the top: the place may hold nothing.
    pub fn is_slot(&self, t: Ty<'tcx>) -> bool {
        match t.kind() { ty::Adt(a, _) if a.is_union() => matches!(self.kind(t), New(..)), _ => match self.kind(t) { New(_, t) => self.is_slot(t), _ => false } }
    }

    fn kind_new(&self, t: Ty<'tcx>) -> Kind<'tcx> {
        let tcx = self.tcx;
        if self.sized(t) && self.void(t) { return Void }
        match t.kind() {
            ty::Bool => Bool,
            ty::Char => Num(32, false, false),
            ty::Int(i) => { let b = i.bit_width().unwrap_or(32) as u8; if b > 32 { Big(b, true) } else { Num(b, true, false) } }
            ty::Uint(i) => { let b = i.bit_width().unwrap_or(32) as u8; if b > 32 { Big(b, false) } else { Num(b, false, false) } }
            ty::Float(f) => match f.bit_width() { 32 => Num(32, true, true), 64 => Num(64, true, true), n => Unsupported(format!("f{n}")) },
            ty::Never | ty::FnDef(..) => Void,
            ty::FnPtr(..) => Fn,
            ty::Pat(b, _) => self.kind(*b),
            ty::Ref(_, i, m) => self.ptr_kind(*i, if m.is_mut() { 1 } else { 0 }),
            ty::RawPtr(i, _) => self.ptr_kind(*i, 2),
            ty::Array(e, n) => Arr(*e, n.try_to_target_usize(tcx).unwrap_or(0)),
            ty::Slice(_) | ty::Str | ty::Dynamic(..) => Unsupported(format!("unsized {t}")),
            // an async closure (`async |x| ..`) is, like a closure, what it captures
            ty::Tuple(_) | ty::Closure(..) | ty::CoroutineClosure(..) => self.struct_kind(t, FIRST_VARIANT),
            ty::Adt(a, args) => {
                let p = if a.did().is_local() { String::new() } else { overlay::path(tcx, a.did()) };
                match p.as_str() {
                    "alloc::boxed::Box" => return self.ptr_kind(args.types().next().unwrap(), 1),
                    "alloc::vec::Vec" | "alloc::raw_vec::RawVec" => return Vec(args.types().next().unwrap()),
                    "core::slice::iter::Iter" | "core::slice::iter::IterMut" | "alloc::vec::into_iter::IntoIter" | "core::array::iter::IntoIter" => return SliceIter(args.types().next().unwrap()),
                    "core::fmt::Arguments" => return Args,
                    "core::fmt::rt::Argument" => return Arg,
                    _ => {}
                }
                if !self.sized(t) { return Struct }
                if let Some(n) = self.flat_array(t) { return Arr(args.types().next().unwrap(), n) }
                if a.is_enum() { return self.enum_kind(t, *a, *args) }
                self.struct_kind(t, FIRST_VARIANT)
            }
            // an `async fn`, `async {}` or generator: an object of its own class, with the state in `$tag`
            ty::Coroutine(..) => EnumClass,
            _ => Unsupported(format!("type {t}")),
        }
    }
    /// generic-array builds `GenericArray<T, N>` as a tree of `#[repr(C)]` structs and uses it only as `[T; N]`
    /// (through pointer casts), so for numbers it is represented as that array. Its fields are views onto parts of it.
    pub fn flat_array(&self, t: Ty<'tcx>) -> Option<u64> {
        let ty::Adt(a, args) = t.kind() else { return None };
        if a.did().is_local() || self.tcx.crate_name(a.did().krate).as_str() != "generic_array" { return None }
        let name = self.tcx.item_name(a.did());
        if !matches!(name.as_str(), "GenericArray" | "GenericArrayImplEven" | "GenericArrayImplOdd") { return None }
        let e = args.types().next()?;
        if !matches!(self.kind(e), Num(..) | Big(..) | Bool) { return None }
        let (sz, es) = (self.layout(t).size.bytes(), self.layout(e).size.bytes());
        if es == 0 || sz % es != 0 { return None }
        Some(sz / es)
    }
    /// A union whose fields are all numbers or arrays of numbers (ppv-lite86's vec128_storage): it is its bytes, a
    /// Uint8Array, and each field is a typed view onto them, so writing one field and reading another reinterprets bits.
    pub fn byte_union(&self, t: Ty<'tcx>) -> bool {
        if !t.is_union() || !self.sized(t) || self.layout(t).size.bytes() == 0 { return false }
        let fs = self.fields(t, FIRST_VARIANT);
        // two or more real fields; MaybeUninit (`uninit: ()` and the value) stays as it is
        // (and structs made of numbers, bools, fieldless enums, byte arrays and such structs: their members read and
        // written through the bytes, cg.rs `byte_layout`, docs/FLATTEN.md)
        fs.len() >= 2 && fs.iter().all(|(_, f)| matches!(self.kind(self.peel(*f)), Num(..) | Big(..)) || matches!(self.kind(self.peel(*f)), Arr(e, _) if self.storage(e) != "Array" && matches!(self.kind(e), Num(..) | Big(..))) || self.plain_struct(*f, 0))
    }
    /// A struct whose bytes say all of it: numbers, bools, fieldless enums, byte arrays and such structs (what cg.rs
    /// `byte_layout` describes)
    pub fn plain_struct(&self, t: Ty<'tcx>, depth: u32) -> bool {
        let t = self.peel(t);
        if depth > 4 || !matches!(self.kind(t), Struct) || !self.sized(t) || t.is_union() { return false }
        self.fields(t, FIRST_VARIANT).iter().all(|(_, f)| self.void(*f) || match self.kind(self.peel(*f)) {
            Num(..) | Big(..) | Bool | EnumNum => true,
            Arr(e, _) => matches!(self.kind(e), Num(8, ..)),
            Struct => self.plain_struct(*f, depth + 1),
            _ => false,
        })
    }
    fn struct_kind(&self, t: Ty<'tcx>, v: VariantIdx) -> Kind<'tcx> {
        let fs = self.fields(t, v);
        let live: std::vec::Vec<_> = fs.iter().enumerate().filter(|(_, f)| !self.void_or_unsized(f.1)).collect();
        match live.as_slice() {
            [] => Void,
            // port's `Identity<T>` (port/src/obj.rs, what an `Obj` points at on the web): `T` itself when `T` is a JS object,
            // which has identity already; otherwise an object holding it, so that two `Obj`s of equal plain values (two
            // `None`s) are two objects, as JS's are
            [(i, f)] if self.is_identity(t) => if self.ind(f.1) { New(FieldIdx::from_usize(*i), f.1) } else { Struct },
            // a one-field struct in the program itself stays a class, because its field has a name worth keeping
            [(_, f)] if matches!(t.kind(), ty::Adt(a, _) if a.did().is_local() && a.is_struct() && !a.repr().transparent()) && !f.0.starts_with('_') => Struct,
            [(i, f)] => New(FieldIdx::from_usize(*i), f.1),
            // a union keeps each field separately, which is only right if the field read is the field last written
            _ if self.byte_union(t) => Arr(self.tcx.types.u8, self.layout(t).size.bytes()),
            _ => if t.is_union() && live.iter().all(|(_, f)| matches!(self.kind(self.peel(f.1)), Bool | Num(..) | Big(..)) || matches!(self.kind(self.peel(f.1)), Arr(e, _) if self.storage(e) != "Array")) && live.iter().all(|(_, f)| self.layout(f.1).size == self.layout(live[0].1.1).size) { Unsupported(format!("union {t} used to reinterpret bits")) } else { Struct },
        }
    }
    fn void_or_unsized(&self, t: Ty<'tcx>) -> bool { self.sized(t) && self.void(t) }
    /// `core::any::TypeId`
    pub fn is_type_id(&self, t: Ty<'tcx>) -> bool { matches!(t.kind(), ty::Adt(a, _) if a.is_struct() && self.tcx.crate_name(a.did().krate).as_str() == "core" && crate::overlay::path(self.tcx, a.did()) == "core::any::TypeId") }
    /// Whether `t` is a pointer through which a TypeId's array could be written in place: a `&mut` or `*mut` to a
    /// TypeId, to an array or slice of them, or to a wrapper kept as one (`Cell<TypeId>`, `MaybeUninit<TypeId>`).
    /// (A pointer to a struct holding a TypeId field replaces the field, never writing into its array.) `mem::swap`,
    /// sorting, `ptr::write` and `Cell::set` all have such a pointer in some function they compile to.
    pub fn type_id_writes(&self, t: Ty<'tcx>) -> bool {
        let pointee = match t.kind() { ty::Ref(_, p, m) | ty::RawPtr(p, m) if m.is_mut() => *p, _ => return false };
        self.holds_type_id(pointee, 0)
    }
    fn holds_type_id(&self, t: Ty<'tcx>, depth: u32) -> bool {
        if depth > 8 { return true }
        if self.is_type_id(t) { return true }
        match t.kind() {
            ty::Array(e, _) | ty::Slice(e) => self.holds_type_id(*e, depth + 1),
            ty::Adt(..) if self.sized(t) => match self.kind(t) { Kind::New(_, i) => self.holds_type_id(i, depth + 1), _ => false },
            _ => false,
        }
    }
    /// port's `Identity<T>` (see struct_kind)
    fn is_identity(&self, t: Ty<'tcx>) -> bool {
        matches!(t.kind(), ty::Adt(a, _) if a.is_struct() && self.tcx.crate_name(a.did().krate).as_str() == "port" && crate::overlay::path(self.tcx, a.did()) == "port::obj::imp::Identity")
    }
    /// Is field `i` the only field of struct `t` that holds anything, so that `t` is kept as that field (struct_kind's
    /// `New`)? Asked of unsized structs too (`core::error::Request`, a wrapper of `Tagged<dyn Erased>`).
    pub fn newtype_field(&self, t: Ty<'tcx>, i: usize) -> bool {
        let ty::Adt(a, _) = t.kind() else { return false };
        if !a.is_struct() { return false }
        let fs = self.fields(t, FIRST_VARIANT);
        let live: std::vec::Vec<_> = fs.iter().enumerate().filter(|(_, f)| !self.void_or_unsized(f.1)).collect();
        match live.as_slice() {
            // (port's `Identity<T>` is its field only when that is a JS object: struct_kind)
            [(j, f)] if self.is_identity(t) => self.ind(f.1) && *j == i,
            [(_, f)] if a.did().is_local() && !a.repr().transparent() && !f.0.starts_with('_') => false,
            [(j, _)] => *j == i,
            _ => false,
        }
    }
    fn enum_kind(&self, t: Ty<'tcx>, a: ty::AdtDef<'tcx>, _args: ty::GenericArgs<'tcx>) -> Kind<'tcx> {
        let n = a.variants().len();
        if n == 0 { return Void }
        let live: std::vec::Vec<std::vec::Vec<(FieldIdx, Ty<'tcx>)>> = a.variants().indices().map(|v| self.fields_live(t, v)).collect();
        if live.iter().all(|f| f.is_empty()) {
            if n == 1 { return Void }
            // (its discriminants are JS numbers, 32-bit: one wider, `#[repr(u64)]`'s 0xdead_beef_cafe or i128's 1 << 100,
            // is refused where it is used rather than kept imprecisely)
            for v in a.variants().indices() {
                if let Some(d) = t.discriminant_for_variant(self.tcx, v) {
                    let sz = self.layout(d.ty).size;
                    let ok = if d.ty.is_signed() { (i32::MIN as i128..=i32::MAX as i128).contains(&sz.sign_extend(d.val)) } else { d.val <= u32::MAX as u128 };
                    if !ok { return Unsupported(format!("enum {t} with a discriminant wider than 32 bits")) }
                }
            }
            return EnumNum
        }
        if n == 1 { return if live[0].len() == 1 { New(live[0][0].0, live[0][0].1) } else { Struct } }
        if n == 2 {
            let e = live.iter().position(|f| f.is_empty());
            if let Some(e) = e { let s = 1 - e; if live[s].len() == 1 && !self.nullish(live[s][0].1) { return EnumOpt { some: VariantIdx::from_usize(s), field: live[s][0].0, ty: live[s][0].1 } } }
            if live[0].len() == 1 && live[1].len() == 1 && is_path(self.tcx, a.did(), "core::result::Result") && std::env::var_os("JS_RESULT_CLASS").is_none() {
                return self.err_kind(t, &live)
            }
        }
        self.any_kind(t, a, &live)
    }
    /// An enum as plain JS values (`EnumAny`) when every variant holds at most one value, the JS values each variant
    /// can be (`cats`) are told apart by `typeof`, `=== null` or `$isDyn`, and no two variants' sets meet. The
    /// variants without a value are null when no value can be, or else their discriminant numbers when no value is a
    /// number. Refused (a class): Option and Result (kept as they are for JS imports, and Result has its own), enums
    /// with a `repr` (their bytes may be read), a Copy enum holding a value it points at (rt.js's generic copies
    /// clone any object with `$clone`; see err_kind), and an enum that comes back to itself while deciding.
    fn any_kind(&self, t: Ty<'tcx>, a: ty::AdtDef<'tcx>, live: &[std::vec::Vec<(FieldIdx, Ty<'tcx>)>]) -> Kind<'tcx> {
        if std::env::var_os("JS_ENUM_CLASS").is_some() { return EnumClass }
        if is_path(self.tcx, a.did(), "core::option::Option") || is_path(self.tcx, a.did(), "core::result::Result") { return EnumClass }
        let r = a.repr();
        if r.c() || r.int.is_some() || r.transparent() || r.simd() || r.packed() || r.align.is_some() { return EnumClass }
        if live.iter().any(|f| f.len() > 1) { return EnumClass }
        self.deciding.borrow_mut().push((t, false));
        let pay: Option<std::vec::Vec<u8>> = live.iter().filter(|f| f.len() == 1).map(|f| self.cats(f[0].1)).collect();
        let lent = live.iter().any(|f| f.len() == 1 && self.lent(f[0].1));
        let (_, cyclic) = self.deciding.borrow_mut().pop().unwrap();
        let Some(pay) = pay else { return EnumClass };
        if cyclic || (lent && self.copyable(t)) { return EnumClass }
        let mut all = 0u8;
        for c in &pay { if c & all != 0 || *c == 0 { return EnumClass } all |= c }
        let bare = live.iter().filter(|f| f.is_empty()).count();
        let konst = if bare == 0 { 0 } else if bare == 1 && all & cat::NULL == 0 { cat::NULL } else if all & cat::NUM == 0 { cat::NUM } else { return EnumClass };
        if konst == cat::NUM && a.variants().indices().any(|v| live[v.as_usize()].is_empty() && !matches!(self.discr(t, v), crate::js::E::Tag(..) | crate::js::E::Num(_))) { return EnumClass }
        let mut pay = pay.into_iter();
        let mut arms: std::vec::Vec<Arm<'tcx>> = a.variants().indices().map(|v| match live[v.as_usize()].as_slice() {
            [] => Arm { v, field: None, cats: konst },
            [(f, ft)] => Arm { v, field: Some((*f, *ft)), cats: pay.next().unwrap() },
            _ => unreachable!(),
        }).collect();
        // tested in this order: the cheap tests first, a trait object's after them, and any other object last (it has
        // no test of its own, being what is left)
        arms.sort_by_key(|a| if a.cats & cat::OBJ != 0 { 3 } else if a.cats & cat::DYN != 0 { 2 } else if a.field.is_none() { 0 } else { 1 });
        EnumAny(arms)
    }
    /// What JS values a value of this type can be (`cat`), or None when it may be any.
    pub fn cats(&self, t: Ty<'tcx>) -> Option<u8> {
        Some(match self.kind(t) {
            Bool => cat::BOOL,
            Num(..) | EnumNum => cat::NUM,
            Big(..) => cat::BIG,
            Dyn => cat::DYN,
            Struct | EnumClass | Vec(_) | SliceIter(_) | Ref(_) | Arr(..) => cat::OBJ,
            New(_, i) | RefVal(i) => self.cats(i)?,
            EnumOpt { ty, .. } => self.cats(ty)? | cat::NULL,
            EnumErr { okty, .. } => self.cats(okty)? | cat::OBJ,
            EnumAny(arms) => arms.iter().fold(0, |c, a| c | a.cats),
            _ => return None,
        })
    }
    /// `Result<T, E>` as `T | $Err`, unless a `T` value can be a `$Err` (`may_be_err`). Deciding looks at `T`'s
    /// kind, which may come back to this type (`struct T(&'static Result<T, E>)`): then the answer is the class, and
    /// the kinds worked out on the way, which saw the class, stay right.
    fn err_kind(&self, t: Ty<'tcx>, live: &[std::vec::Vec<(FieldIdx, Ty<'tcx>)>]) -> Kind<'tcx> {
        self.deciding.borrow_mut().push((t, false));
        let plain = !self.may_be_err(live[0][0].1);
        let (_, cyclic) = self.deciding.borrow_mut().pop().unwrap();
        if cyclic || !plain { return EnumClass }
        // a Copy Result is copied by rt.js's generic copies too (arrays, `[x; N]`, copy_nonoverlapping), which clone any
        // object with a `$clone`: right for an Ok value it owns, wrong for one it only points at
        if self.copyable(t) && self.lent(live[0][0].1) { return EnumClass }
        EnumErr { ok: VariantIdx::from_usize(0), okf: live[0][0].0, okty: live[0][0].1, errf: live[1][0].0, errty: live[1][0].1 }
    }
    /// Could a value of this type be a `$Err` (so that `Result<this, E>` cannot use `instanceof $Err`)? Yes for a
    /// `Result` kept that way, and anything that is it (a newtype, `&Result` passed as its value, `Option<Result>` as
    /// `Result | null`); yes for a raw pointer, which may hold any JS value (`port::js::Js`, a Rust value as a JS
    /// value); no for everything else, which is a primitive or an object of another class.
    /// A pointer to exactly `dyn Fn(..)` (0) or `dyn FnMut(..)` (1), auto traits aside: a JS function calling that
    /// slot (rt.js `$fnDyn`), which is also a trait object (`.p`, `.vt`) to everything else. Not `dyn FnOnce`, whose
    /// call consumes the box.
    pub fn fn_dyn(&self, t: Ty<'tcx>) -> Option<u32> {
        if std::env::var_os("JS_DYN_FN_OBJECT").is_some() { return None }
        let t = match t.kind() { ty::Pat(b, _) => *b, _ => t };
        let inner = match t.kind() { ty::Adt(a, args) if a.is_box() => args.type_at(0), _ => t.builtin_deref(true)? };
        self.fn_dyn_pointee(inner)
    }
    /// `dyn Fn(..)` (0) or `dyn FnMut(..)` (1) itself
    pub fn fn_dyn_pointee(&self, inner: Ty<'tcx>) -> Option<u32> {
        let ty::Dynamic(preds, ..) = inner.kind() else { return None };
        let d = preds.principal_def_id()?;
        let li = self.tcx.lang_items();
        if Some(d) == li.fn_trait() { Some(0) } else if Some(d) == li.fn_mut_trait() { Some(1) } else { None }
    }
    /// Is this value, or something in it, an object it points at rather than owns (`&Point` is the Point)?
    fn lent(&self, t: Ty<'tcx>) -> bool {
        match self.kind(t) {
            Ref(i) => self.ind(i),
            RefVal(i) => !matches!(self.kind(self.peel(i)), Bool | Num(..) | Big(..) | EnumNum | Fn | Void),
            New(_, i) => self.lent(i),
            EnumOpt { ty, .. } => self.lent(ty),
            EnumAny(arms) => arms.iter().any(|a| a.field.is_some_and(|f| self.lent(f.1))),
            _ => false,
        }
    }
    pub fn may_be_err(&self, t: Ty<'tcx>) -> bool {
        match self.kind(t) {
            EnumErr { .. } | Raw(_) | Unsupported(_) => true,
            New(_, i) | RefVal(i) => self.may_be_err(i),
            EnumOpt { ty, .. } => self.may_be_err(ty),
            EnumAny(arms) => arms.iter().any(|a| a.field.is_some_and(|f| self.may_be_err(f.1))),
            _ => false,
        }
    }
    /// Fields that hold a value. Recursive types are behind a pointer, so this ends.
    fn fields_live(&self, t: Ty<'tcx>, v: VariantIdx) -> std::vec::Vec<(FieldIdx, Ty<'tcx>)> {
        self.fields(t, v).into_iter().enumerate().filter(|(_, f)| !self.void(f.1)).map(|(i, f)| (FieldIdx::from_usize(i), f.1)).collect()
    }

    /// The JS array class that stores elements of this type; "Array" for anything that is not a plain number.
    pub fn storage(&self, t: Ty<'tcx>) -> &'static str {
        match self.kind(t) {
            Num(8, false, _) => "Uint8Array", Num(8, true, _) => "Int8Array", Num(16, false, _) => "Uint16Array", Num(16, true, _) => "Int16Array",
            Num(32, false, _) => "Uint32Array", Num(32, true, false) => "Int32Array", Num(32, true, true) => "Float32Array", Num(64, ..) => "Float64Array",
            Big(64, true) => "BigInt64Array", Big(64, false) => "BigUint64Array",
            New(_, t) => self.storage(t),
            // (signed or not as its tag: `#[repr(u8)]`'s 255 is 255, a default enum's -1 is -1)
            EnumNum => {
                let signed = self.enum_signed(t);
                match (self.layout(t).size.bytes(), signed) { (1, true) => "Int8Array", (1, false) => "Uint8Array", (2, true) => "Int16Array", (2, false) => "Uint16Array", (_, true) => "Int32Array", (_, false) => "Uint32Array" }
            }
            _ => "Array",
        }
    }
    /// Has JS identity, looking through newtypes.
    pub fn ind(&self, t: Ty<'tcx>) -> bool { self.kind(self.peel(t)).indirect() }
    /// Resolve newtypes to what is actually stored.
    /// Whether a fieldless enum's tag is signed (its discriminants, JS numbers, are then i32s, else u32s)
    pub fn enum_signed(&self, t: Ty<'tcx>) -> bool { match self.layout(t).backend_repr { rustc_abi::BackendRepr::Scalar(sc) => !matches!(sc.primitive(), rustc_abi::Primitive::Int(_, false)), _ => true } }
    pub fn peel(&self, mut t: Ty<'tcx>) -> Ty<'tcx> { while let New(_, i) = self.kind(t) { t = i } t }
}
/// A property name that can follow `this.`: a capture of a tuple field is called `0`
fn ident(c: String) -> String { if c.is_empty() || c.as_bytes()[0].is_ascii_digit() { format!("_{c}") } else { c } }
pub fn clean(n: &str, i: usize) -> String {
    let s: String = n.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '$' { c } else { '_' }).collect();
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { format!("c{i}") } else { s }
}
