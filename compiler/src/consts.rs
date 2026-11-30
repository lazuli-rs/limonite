//! Compile-time constants -> JS expressions.
use crate::cg::Cx;
use crate::js::*;
use crate::rep::Kind;
use rustc_abi::{FIRST_VARIANT, Size, TagEncoding, VariantIdx, Variants};
use rustc_middle::mir::ConstValue;
use rustc_middle::mir::interpret::{AllocId, GlobalAlloc, Scalar};
use rustc_middle::ty::{self, Ty};

#[derive(Clone)]
pub enum Src { Alloc(AllocId, u64), Scalar(Scalar), }

impl<'tcx> Cx<'tcx> {
    pub fn const_value(&self, v: ConstValue, t: Ty<'tcx>) -> Result<E, String> {
        match v {
            ConstValue::ZeroSized => self.zst(t),
            ConstValue::Scalar(s) => self.decode(&Src::Scalar(s), 0, t),
            ConstValue::Slice { alloc_id, meta } => self.slice_const(alloc_id, 0, meta, t),
            ConstValue::Indirect { alloc_id, offset } => self.decode(&Src::Alloc(alloc_id, offset.bytes()), 0, t),
        }
    }
    fn zst(&self, t: Ty<'tcx>) -> Result<E, String> {
        Ok(match self.kind(t) {
            Kind::Void => E::Undef,
            // `[]`, or n zero-sized elements (`[[u8; 0]; 5]` has five, each an empty array)
            Kind::Arr(e, n) => if n == 0 || self.void(e) { if self.storage(e) == "Array" { E::Arr(vec![]) } else { E::New(self.storage(e).into(), vec![num(0)]) } } else { let x = self.zst(e)?; self.array_lit(e, (0..n).map(|_| x.clone()).collect()) },
            Kind::EnumNum => num(0),
            Kind::New(_, i) => return self.zst(i),
            k => return Err(format!("zero-sized constant of type {t} {k:?}")),
        })
    }
    fn bytes(&self, s: &Src, off: u64, n: u64) -> Option<u128> {
        match s {
            Src::Scalar(Scalar::Int(i)) => { let v = i.to_bits(i.size()); Some((v >> (off * 8)) & (if n >= 16 { u128::MAX } else { (1u128 << (n * 8)) - 1 })) }
            Src::Scalar(_) => None,
            Src::Alloc(id, base) => {
                let Some(a) = self.memory(*id) else { return None };
                let a = a.inner(); let o = (base + off) as usize;
                if o + n as usize > a.len() { return None }
                if a.provenance().ptrs().iter().any(|(p, _)| p.bytes() < (o as u64 + n) && p.bytes() + 4 > o as u64) { return None }
                let b = a.inspect_with_uninit_and_ptr_outside_interpreter(o..o + n as usize);
                Some(b.iter().rev().fold(0u128, |x, b| (x << 8) | *b as u128))
            }
        }
    }
    /// A pointer stored at `off`: provenance and offset into the target, or a plain address.
    fn ptr(&self, s: &Src, off: u64) -> Result<(AllocId, u64), u64> {
        match s {
            Src::Scalar(Scalar::Ptr(p, _)) => { let (pr, o) = p.prov_and_relative_offset(); Ok((pr.alloc_id(), o.bytes())) }
            Src::Scalar(_) => Err(self.bytes(s, off, 4).unwrap_or(0) as u64),
            Src::Alloc(id, base) => {
                let Some(a) = self.memory(*id) else { return Err(0) };
                let a = a.inner(); let o = base + off;
                for (p, pr) in a.provenance().ptrs().iter() {
                    if p.bytes() == o {
                        let b = a.inspect_with_uninit_and_ptr_outside_interpreter(o as usize..o as usize + 4);
                        return Ok((pr.alloc_id(), u32::from_le_bytes(b.try_into().unwrap()) as u64));
                    }
                }
                Err(self.bytes(s, off, 4).unwrap_or(0) as u64)
            }
        }
    }
    /// A value with the right shape and nothing in it: objects for structs and enums, so that writes through a
    /// pointer to them have somewhere to go.
    pub fn blank(&self, t: Ty<'tcx>) -> E {
        match self.kind(t) {
            Kind::New(_, i) => self.blank(i),
            Kind::Struct => { let a = self.fields(t, FIRST_VARIANT).into_iter().filter(|f| !self.void(f.1)).map(|f| self.blank(f.1)).collect(); E::New(self.class(t), a) }
            Kind::Arr(e, n) => match self.storage(e) { "Array" => E::New("Array".into(), vec![num(n as u32)]), s => E::New(s.into(), vec![num(n as u32)]) },
            Kind::EnumClass => E::New(self.class(t), vec![]),
            _ => E::Undef,
        }
    }
    /// A blank for a heap allocation that is its own pointer and is written whole through it (`Box::new_uninit`, which
    /// `Box::clone` writes the clone through): like `blank`, but a String or Vec is an empty one, which the write fills
    /// in place (`$set`), not nothing
    pub fn blank_box(&self, t: Ty<'tcx>) -> E {
        match self.kind(t) {
            Kind::New(..) if self.is_string(t) => E::New("Text".into(), vec![E::Str(String::new())]),
            Kind::Vec(e) => E::New("Vec".into(), vec![match self.storage(e) { "Array" => E::Arr(vec![]), s => E::New(s.into(), vec![num(0)]) }, num(0)]),
            Kind::New(_, i) if !self.is_string(t) => self.blank_box(i),
            _ => self.blank(t),
        }
    }
    /// A blank for fresh raw memory that may be written one field at a time (a class's `$blank`): like `blank`, but an
    /// array of objects gets a blank object in every element (the slots of std's channel blocks).
    pub fn blank_filled(&self, t: Ty<'tcx>) -> E {
        match self.kind(t) {
            Kind::New(_, i) => self.blank_filled(i),
            Kind::Struct => { let a = self.fields(t, FIRST_VARIANT).into_iter().filter(|f| !self.void(f.1)).map(|f| self.blank_filled(f.1)).collect(); E::New(self.class(t), a) }
            Kind::Arr(e, n) if n > 0 && self.storage(e) == "Array" && matches!(self.kind(self.peel(e)), Kind::Struct | Kind::EnumClass | Kind::Arr(..)) =>
                E::Call(b(glob("Array.from")), vec![E::Obj(vec![("length".into(), num(n as u32))]), E::Arrow(vec![], vec![], Some(b(self.blank_filled(e))))]),
            _ => self.blank(t),
        }
    }
    /// Whether none of these bytes of a constant are initialized (a `MaybeUninit` not yet written).
    fn all_uninit(&self, s: &Src, off: u64, n: u64) -> bool {
        let Src::Alloc(id, base) = s else { return false };
        let Some(a) = self.memory(*id) else { return false };
        let a = a.inner(); let o = base + off;
        if n == 0 || o + n > a.len() as u64 { return false }
        (o..o + n).all(|i| !a.init_mask().is_range_initialized(rustc_middle::mir::interpret::AllocRange { start: rustc_abi::Size::from_bytes(i), size: rustc_abi::Size::from_bytes(1) }).is_ok())
    }
    pub fn decode(&self, s: &Src, off: u64, t: Ty<'tcx>) -> Result<E, String> {
        let uninit = || format!("constant of type {t} has no value");
        let l = self.layout(t);
        // a union whose bytes were never written (`MaybeUninit::uninit()`, the inside of an empty `OnceLock`)
        if t.ty_adt_def().is_some_and(|a| a.is_union()) && self.all_uninit(s, off, l.size.bytes()) { return Ok(self.blank(t)) }
        Ok(match self.kind(t) {
            Kind::Void => E::Undef,
            Kind::Bool => match self.bytes(s, off, 1) { Some(b) => E::Bool(b != 0), None => E::Undef },
            Kind::Num(bits, signed, float) => match self.bytes(s, off, bits as u64 / 8) { None => E::Undef, Some(b) => match (bits, signed, float) {
                // (a NaN with a sign or payload of its own, made from its bits as `from_bits` is at run time: JS's `NaN` has
                // one, the canonical quiet NaN, and the bits are observable, `to_bits`, `total_cmp`)
                (32, _, true) if f32::from_bits(b as u32).is_nan() && b as u32 != 0x7fc0_0000 => crate::js::call("$u32f", vec![num(b as u32)]),
                (64, _, true) if f64::from_bits(b as u64).is_nan() && b as u64 != 0x7ff8_0000_0000_0000 => crate::js::call("$u64f", vec![E::Big((b as u64).to_string())]),
                (32, _, true) => E::Num(f32::from_bits(b as u32) as f64),
                (64, _, true) => E::Num(f64::from_bits(b as u64)),
                (8, true, _) => num(b as u8 as i8), (16, true, _) => num(b as u16 as i16), (32, true, _) => num(b as u32 as i32),
                _ => num(b as u32),
            } },
            Kind::Big(bits, signed) => match self.bytes(s, off, bits as u64 / 8) { None => E::Undef, Some(b) => E::Big(match (bits, signed) { (64, true) => (b as u64 as i64).to_string(), (128, true) => (b as i128).to_string(), _ => b.to_string() }) },
            Kind::New(..) if self.is_string(t) => E::New("Text".into(), vec![E::Str(String::new())]),
            Kind::New(i, f) => self.decode(s, off + l.fields.offset(i.as_usize()).bytes(), f)?,
            Kind::Struct => {
                let mut a = vec![];
                // a union holds one live field (LazyLock's `Data` before it runs is its `fn` and no value): a field
                // whose bytes were not written stays blank
                let union = t.ty_adt_def().is_some_and(|a| a.is_union());
                for (i, (_, f)) in self.fields(t, FIRST_VARIANT).into_iter().enumerate() { if !self.void(f) {
                    let v = self.decode(s, off + l.fields.offset(i).bytes(), f);
                    a.push(match v { Err(_) if union => self.blank(f), v => v? })
                } }
                E::New(self.class(t), a)
            }
            Kind::Arr(e, n) => {
                let sz = self.layout(e).size.bytes();
                let mut a = vec![];
                for i in 0..n { a.push(self.decode(s, off + i * sz, e)?) }
                self.array_lit(e, a)
            }
            Kind::EnumNum => { let v = self.variant_at(s, off, t).ok_or_else(uninit)?; self.discr(t, v) }
            Kind::EnumOpt { some, field, ty } => {
                let v = self.variant_at(s, off, t).ok_or_else(uninit)?;
                if v == some { let vl = self.for_variant(t, v); self.decode(s, off + vl.fields.offset(field.as_usize()).bytes(), ty)? } else { E::Null }
            }
            Kind::EnumErr { ok, okf, okty, errf, errty } => {
                let v = self.variant_at(s, off, t).ok_or_else(uninit)?;
                let vl = self.for_variant(t, v);
                if v == ok { self.decode(s, off + vl.fields.offset(okf.as_usize()).bytes(), okty)? } else { self.make_err(t, self.decode(s, off + vl.fields.offset(errf.as_usize()).bytes(), errty)?) }
            }
            Kind::EnumAny(arms) => {
                let v = self.variant_at(s, off, t).ok_or_else(uninit)?;
                let a = match arms.iter().find(|a| a.v == v).and_then(|a| a.field) {
                    Some((f, ft)) => { let vl = self.for_variant(t, v); vec![self.decode(s, off + vl.fields.offset(f.as_usize()).bytes(), ft)?] }
                    None => vec![],
                };
                self.any_value(t, v, a)?
            }
            Kind::EnumClass => {
                let v = self.variant_at(s, off, t).ok_or_else(|| { let l = self.layout(t); format!("{} (tag {:?}, at {off}, {})", uninit(), match &l.variants { Variants::Multiple { tag_encoding, tag_field, .. } => format!("{tag_encoding:?} field {tag_field:?}"), v => format!("{v:?}").chars().take(40).collect() }, match s { Src::Scalar(x) => format!("scalar {x:?}"), Src::Alloc(..) => "memory".into() }) })?;
                let vl = self.for_variant(t, v);
                let mut a = vec![];
                for (i, (_, f)) in self.fields(t, v).into_iter().enumerate() { if !self.void(f) { a.push(self.decode(s, off + vl.fields.offset(i).bytes(), f)?) } }
                self.make_variant(t, v, a)
            }
            Kind::RefVal(i) => match self.ptr(s, off) { Ok((id, 0)) if matches!(self.tcx.global_alloc(id), GlobalAlloc::Static(_)) => { let GlobalAlloc::Static(d) = self.tcx.global_alloc(id) else { unreachable!() }; deref(self.static_ptr(d)?) } Ok((id, o)) => { self.decode(&Src::Alloc(id, o), 0, i)? } Err(_) => return Err(uninit()) },
            Kind::Ref(i) | Kind::Raw(i) => match self.ptr(s, off) {
                Ok((id, o)) => self.alloc_ptr(id, o, i)?,
                Err(0) => E::Null,
                Err(a) => E::New("Addr".into(), vec![num(a as u32)]),
            },
            Kind::Slice(e) => {
                let n = self.bytes(s, off + 4, 4).ok_or_else(uninit)? as u64;
                match self.ptr(s, off) { Ok((id, o)) => self.slice_const(id, o, n, t)?, Err(_) => E::New("Slice".into(), vec![self.array_lit(e, vec![]), num(0), num(n as u32)]) }
            }
            Kind::Dyn => {
                let (Ok((id, o)), Ok((vt, _))) = (self.ptr(s, off), self.ptr(s, off + 4)) else { return Err(uninit()) };
                let GlobalAlloc::VTable(ct, preds) = self.tcx.global_alloc(vt) else { return Err("vtable constant".into()) };
                self.rc_facts.borrow_mut().const_vtables.insert((ct, preds.principal_def_id()));
                let p = if self.void(ct) { E::Undef } else { self.alloc_ptr(id, o, ct)? };
                self.dyn_ptr(t, p, self.vtable(ct, preds.principal())?)
            }
            Kind::Fn => match self.ptr(s, off) {
                Ok((id, _)) => match self.tcx.global_alloc(id) { GlobalAlloc::Function { instance } => glob(&self.fn_name(instance)), _ => return Err("function constant".into()) },
                // an integer made a function pointer (`transmute::<usize, fn()>(1)`, futures 0.1's sentinels): a bare
                // address, which `as usize` gives back and which cannot be called
                Err(_) => match self.bytes(s, off, 4) { Some(n) if n != 0 => E::New("Addr".into(), vec![num(n as u32)]), _ => return Err(uninit()) },
            },
            Kind::Vec(e) => E::New("Vec".into(), vec![self.array_lit(e, vec![]), num(0)]),
            // a constant fmt::Arguments can only be a literal: it is that &'static str
            Kind::Args => call("$s", vec![E::Str(self.args_const(s, off)?)]),
            // (a type the output cannot hold says why itself)
            Kind::Unsupported(m) => return Err(m),
            k => return Err(format!("constant of type {t} ({k:?})")),
        })
    }
    fn args_const(&self, s: &Src, off: u64) -> Result<String, String> {
        let n = self.bytes(s, off + 4, 4).ok_or("format arguments constant")? as u64;
        let (id, o) = self.ptr(s, off).map_err(|_| "format arguments constant".to_string())?;
        self.read_str(id, o, n >> 1).ok_or("format arguments constant".into())
    }
    pub fn read_bytes(&self, id: AllocId, o: u64, n: u64) -> Option<Vec<u8>> {
        let Some(a) = self.memory(id) else { return None };
        Some(a.inner().inspect_with_uninit_and_ptr_outside_interpreter(o as usize..(o + n) as usize).to_vec())
    }
    pub fn alloc_len(&self, id: AllocId) -> Option<u64> { self.memory(id).map(|a| a.inner().len() as u64) }
    /// The bytes behind an allocation: constant memory, or a static's initial value (a constant may point into a static)
    pub fn memory(&self, id: AllocId) -> Option<rustc_middle::mir::interpret::ConstAllocation<'tcx>> {
        match self.tcx.global_alloc(id) {
            GlobalAlloc::Memory(a) => Some(a),
            GlobalAlloc::Static(d) if !self.tcx.is_foreign_item(d) => self.tcx.eval_static_initializer(d).ok(),
            _ => None,
        }
    }
    pub fn read_str(&self, id: AllocId, o: u64, n: u64) -> Option<String> { String::from_utf8(self.read_bytes(id, o, n)?).ok() }
    fn slice_const(&self, id: AllocId, o: u64, n: u64, t: Ty<'tcx>) -> Result<E, String> {
        let inner = t.builtin_deref(true).unwrap_or(t);
        if matches!(self.tcx.struct_tail_for_codegen(inner, self.env).kind(), ty::Str) {
            if let Some(s) = self.read_str(id, o, n) { return Ok(call("$s", vec![E::Str(s)])) }
        }
        let Kind::Slice(e) = self.kind(t) else { return Err(format!("slice constant {t}")) };
        let sz = self.layout(e).size.bytes();
        // u8 slices that are text stay readable
        let key = format!("slice {id:?} {o} {n} {e}");
        if let Some(g) = self.hoisted.borrow().get(&key) { return Ok(E::New("Slice".into(), vec![glob(g), num(0), num(n as u32)])) }
        let mut a = vec![];
        for i in 0..n { a.push(self.decode(&Src::Alloc(id, o + i * sz), 0, e)?) }
        let lit = self.array_lit(e, a);
        let g = self.hoist(&key, "DATA", lit);
        Ok(E::New("Slice".into(), vec![glob(&g), num(0), num(n as u32)]))
    }
    /// A pointer to constant memory or a static.
    pub fn alloc_ptr(&self, id: AllocId, o: u64, t: Ty<'tcx>) -> Result<E, String> {
        match self.tcx.global_alloc(id) {
            GlobalAlloc::Static(d) => { let e = self.static_ptr(d)?; if o != 0 { return Err("pointer into a static".into()) } Ok(e) }
            GlobalAlloc::Function { instance } => Ok(glob(&self.fn_name(instance))),
            GlobalAlloc::Memory(_) => {
                let key = format!("ptr {id:?} {o} {t}");
                if let Some(g) = self.hoisted.borrow().get(&key) { return Ok(glob(g)) }
                let st = self.storage(t);
                // a pointer to a number may be the start of a run of them
                if st != "Array" {
                    let sz = self.layout(t).size.bytes();
                    let n = (self.alloc_len(id).unwrap_or(0).saturating_sub(o)) / sz;
                    if n != 1 {
                        let total = self.alloc_len(id).unwrap_or(0) / sz;
                        let akey = format!("arr {id:?} {t}");
                        let have = self.hoisted.borrow().get(&akey).cloned();
                        let g = match have { Some(g) => g, None => {
                            let mut a = vec![]; for i in 0..total { a.push(self.decode(&Src::Alloc(id, i * sz), 0, t)?) }
                            let lit = self.array_lit(t, a); self.hoist(&akey, "DATA", lit) } };
                        return Ok(E::New("Elem".into(), vec![glob(&g), num((o / sz) as u32)]));
                    }
                }
                let v = self.decode(&Src::Alloc(id, o), 0, t)?;
                let lit = if self.ind(t) { v } else { E::New("Cell".into(), vec![v]) };
                Ok(glob(&self.hoist(&key, "CONST", lit)))
            }
            // a piece of a TypeId's hash: the offset is the bits, as in LLVM's backend
            GlobalAlloc::TypeId { .. } => Ok(call("$addr", vec![num(o as u32)])),
            g => Err(format!("pointer constant to {}", format!("{g:?}").chars().take(120).collect::<String>())),
        }
    }
    /// `String` (a constant one is always empty)
    pub fn is_string(&self, t: Ty<'tcx>) -> bool { matches!(t.kind(), ty::Adt(a, _) if self.tcx.opt_item_name(a.did()).is_some_and(|n| n.as_str() == "String") && crate::overlay::path(self.tcx, a.did()) == "alloc::string::String") }
    pub fn array_lit(&self, e: Ty<'tcx>, a: Vec<E>) -> E {
        match self.storage(e) {
            // a table of short typed rows ([[u8; 4]; N]) is one flat array cut into rows when the module loads
            "Array" if a.len() >= 4 && a.iter().all(|x| matches!(x, E::Call(f, r) if matches!(&**f, E::Mem(c, m) if m == "of" && **c == *match &a[0] { E::Call(g, _) => match &**g { E::Mem(c0, _) => &**c0, _ => &E::Null }, _ => &E::Null }) && r.len() == match &a[0] { E::Call(_, r0) => r0.len(), _ => 0 })) => {
                let (E::Call(f, r0), m) = (&a[0], 0) else { unreachable!() }; let _ = m;
                let n = r0.len() as u32;
                let flat: Vec<E> = a.iter().flat_map(|x| match x { E::Call(_, r) => r.clone(), _ => vec![] }).collect();
                E::Call(b(glob("$rows")), vec![E::Call(f.clone(), flat), num(n)])
            }
            "Array" => E::Arr(a.into_iter().map(|x| if x == E::Undef { E::Undef } else { x }).collect()),
            s => if a.is_empty() { E::New(s.into(), vec![num(0)]) } else if a.len() > 8 && a.iter().all(|x| *x == a[0]) { mcall(E::New(s.into(), vec![num(a.len() as u32)]), "fill", vec![a[0].clone()]) } else { E::Call(b(E::Mem(b(glob(s)), "of".into())), a) },
        }
    }
    pub fn for_variant(&self, t: Ty<'tcx>, v: VariantIdx) -> ty::layout::TyAndLayout<'tcx> {
        let l = self.layout(t);
        l.for_variant(&ty::layout::LayoutCx::new(self.tcx, self.env), v)
    }
    /// For an enum kept as `null` or its one payload (`ControlFlow<bool>`, `Option<char>`), stored natively in the payload's
    /// unused values: the value that stands for the variant without data, if the payload fills the enum at offset 0.
    pub fn niche_of_null(&self, t: Ty<'tcx>, none: VariantIdx) -> Option<u128> {
        let l = self.layout(t);
        let Variants::Multiple { tag, tag_encoding: TagEncoding::Niche { niche_variants, niche_start, .. }, tag_field, .. } = &l.variants else { return None };
        if l.fields.offset(tag_field.as_usize()).bytes() != 0 || tag.size(&self.tcx) != l.size { return None }
        if none < niche_variants.start || none > niche_variants.last { return None }
        let sz = tag.size(&self.tcx);
        Some(sz.truncate(((none.as_u32() - niche_variants.start.as_u32()) as u128).wrapping_add(*niche_start)))
    }
    fn variant_at(&self, s: &Src, off: u64, t: Ty<'tcx>) -> Option<VariantIdx> {
        let l = self.layout(t);
        match &l.variants {
            Variants::Empty => None,
            Variants::Single { index } => Some(*index),
            Variants::Multiple { tag, tag_encoding, tag_field, .. } => {
                let o = off + l.fields.offset(tag_field.as_usize()).bytes();
                let sz: Size = tag.size(&self.tcx);
                let bits = self.bytes(s, o, sz.bytes());
                match tag_encoding {
                    TagEncoding::Direct => {
                        let bits = bits?;
                        let ty::Adt(a, _) = t.kind() else { return None };
                        a.discriminants(self.tcx).find(|(_, d)| sz.truncate(d.val) == bits).map(|x| x.0)
                    }
                    TagEncoding::Niche { untagged_variant, niche_variants, niche_start } => {
                        let Some(bits) = bits else { return Some(*untagged_variant) };
                        let rel = sz.truncate(bits.wrapping_sub(*niche_start));
                        let n = (niche_variants.last.as_u32() - niche_variants.start.as_u32()) as u128;
                        Some(if rel <= n { VariantIdx::from_u32(niche_variants.start.as_u32() + rel as u32) } else { *untagged_variant })
                    }
                }
            }
        }
    }
    pub fn discr(&self, t: Ty<'tcx>, v: VariantIdx) -> E {
        let d = t.discriminant_for_variant(self.tcx, v).map(|d| (d.val, d.ty));
        match d {
            Some((val, dt)) => { let sz = self.layout(dt).size; let n = if dt.is_signed() { sz.sign_extend(val) as i32 as f64 } else { val as f64 }; match t.ty_adt_def() { Some(a) => E::Tag(n, a.variant(v).name.to_string()), None => E::Num(n) } }
            None => num(v.as_u32()),
        }
    }
}
