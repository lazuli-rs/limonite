//! Compiler intrinsics.
use crate::cg::{F, R, wrap};
use crate::js::*;
use crate::rep::Kind;
use rustc_middle::mir::{BinOp, SourceInfo};
use rustc_middle::ty::{self, Instance, Ty};

pub fn load<'tcx>(f: &F<'_, 'tcx>, p: E, t: Ty<'tcx>) -> E {
    let cx = f.cx;
    if cx.void(t) { return E::Undef }
    if cx.ind(t) { cx.flag_raw(t); return if cx.copyable(t) { cx.clone_e(t, deref(p)) } else { cx.clone_e(t, call("$readRaw", vec![p])) } }
    let e = deref(p);
    if cx.copyable(t) && cx.needs_clone(t) { cx.clone_e(t, e) } else { e }
}

pub fn intrinsic<'tcx>(f: &mut F<'_, 'tcx>, name: &str, inst: Instance<'tcx>, a: Vec<(E, Ty<'tcx>)>, dt: Ty<'tcx>, si: SourceInfo) -> R<Option<E>> {
    let cx = f.cx;
    let t0 = inst.args.types().next();
    let x = |i: usize| a.get(i).map(|x| x.0.clone()).unwrap_or(E::Undef);
    let bop = |f: &mut F<'_, 'tcx>, op: BinOp| f.arith(op, a[0].0.clone(), a[1].0.clone(), a[0].1, a[1].1);
    let pointee = |i: usize| a[i].1.builtin_deref(true).unwrap_or(a[i].1);
    if a.is_empty() && !matches!(name, "size_of" | "align_of" | "min_align_of" | "needs_drop" | "abort" | "abort_immediate" | "breakpoint" | "ub_checks" | "contract_checks" | "overflow_checks" | "type_name" | "variant_count" | "caller_location" | "cold_path" | "unreachable" | "assert_inhabited" | "assert_zero_valid" | "assert_mem_uninitialized_valid" | "type_id" | "atomic_fence" | "atomic_singlethreadfence") && !name.starts_with("atomic_fence") && !name.starts_with("atomic_singlethreadfence") { return Err(format!("intrinsic {name} without arguments")) }
    Ok(Some(match name {
        "size_of" => num(cx.layout(t0.unwrap()).size.bytes() as u32),
        "align_of" | "min_align_of" => num(cx.layout(t0.unwrap()).align.bytes() as u32),
        "needs_drop" => E::Bool(cx.drop_matters(t0.unwrap())),
        "black_box" => x(0),
        "assume" | "assert_inhabited" | "assert_zero_valid" | "assert_mem_uninitialized_valid" | "cold_path" | "forget" | "unreachable" => E::Undef,
        "likely" | "unlikely" => x(0),
        "abort" | "abort_immediate" | "breakpoint" => call("$abort", vec![]),
        "ub_checks" | "contract_checks" | "is_val_statically_known" => E::Bool(false),
        "overflow_checks" => E::Bool(cx.tcx.sess.overflow_checks()),
        "read_via_copy" | "volatile_load" | "unaligned_volatile_load" | "typed_swap_nonoverlapping_read" => load(f, x(0), pointee(0)),
        "write_via_move" | "volatile_store" | "unaligned_volatile_store" => {
            let t = pointee(0); if !cx.void(t) { if matches!(cx.kind(cx.peel(t)), Kind::Arr(..)) { f.cur.push(S::Expr(call("$setArr", vec![x(0), x(1)]))); return Ok(Some(E::Undef)) } if cx.ind(t) { cx.flag_raw(t) } f.cur.push(S::Assign(deref(x(0)), x(1))) } E::Undef
        }
        "copy" | "copy_nonoverlapping" | "volatile_copy_memory" | "volatile_copy_nonoverlapping_memory" => {
            // a Copy value kept as an object is duplicated (to_vec, copy_from_slice, copy_within); anything else is moved
            if !cx.void(pointee(0)) {
                let t = pointee(0);
                let dupl = cx.needs_clone(t) && cx.copyable(t);
                if dupl { cx.flag_clone(t) }
                let arrs = matches!(cx.kind(cx.peel(t)), Kind::Arr(..));
                f.cur.push(S::Expr(call(if arrs { "$copyArrs" } else if dupl { "$copyDup" } else { "$copy" }, vec![x(0), x(1), x(2)])))
            } E::Undef
        }
        "write_bytes" => { if !cx.void(pointee(0)) { f.cur.push(S::Expr(call("$writeBytes", vec![x(0), x(1), x(2)]))) } E::Undef }
        "typed_swap_nonoverlapping" => { if !cx.void(pointee(0)) { cx.flag_raw(pointee(0)); f.cur.push(S::Expr(call("$swap", vec![x(0), x(1)]))) } E::Undef }
        // the caller promises the value fits, so truncating is exact
        "float_to_int_unchecked" => {
            let t = E::Call(b(glob("Math.trunc")), vec![x(0)]);
            match cx.kind(dt) { Kind::Big(..) => call("BigInt", vec![t]), Kind::Num(..) => t, k => return Err(format!("float_to_int_unchecked to {k:?}")) }
        }
        "offset" | "arith_offset" => { let n = cx.layout(pointee(0)).size.bytes() as u32; call("$padd", if n == 1 { vec![x(0), x(1)] } else { vec![x(0), x(1), num(n)] }) }
        "ptr_offset_from" | "ptr_offset_from_unsigned" => { let n = cx.layout(pointee(0)).size.bytes() as u32; call("$psub", if n == 1 { vec![x(0), x(1)] } else { vec![x(0), x(1), num(n)] }) }
        "ptr_guaranteed_cmp" => num(2),
        "ptr_metadata" => match f.k(a[0].1) { Kind::Slice(_) => mem(x(0), "len"), Kind::Dyn => mem(x(0), "vt"), _ => E::Undef },
        "slice_get_unchecked" => {
            let s = x(0);
            let el = idx(mem(s.clone(), "b"), bin("+", mem(s, "o"), x(1)));
            return Ok(Some(elem_ref(f, el, dt)));
        }
        "wrapping_add" => bop(f, BinOp::Add)?, "wrapping_sub" => bop(f, BinOp::Sub)?, "wrapping_mul" => bop(f, BinOp::Mul)?,
        "unchecked_add" => bop(f, BinOp::AddUnchecked)?, "unchecked_sub" => bop(f, BinOp::SubUnchecked)?, "unchecked_mul" => bop(f, BinOp::Mul)?,
        "unchecked_div" | "exact_div" => bop(f, BinOp::Div)?, "unchecked_rem" => bop(f, BinOp::Rem)?,
        "unchecked_shl" => bop(f, BinOp::Shl)?, "unchecked_shr" => bop(f, BinOp::Shr)?, "disjoint_bitor" => bop(f, BinOp::BitOr)?,
        "add_with_overflow" | "sub_with_overflow" | "mul_with_overflow" => {
            let op = match name { "add_with_overflow" => BinOp::AddWithOverflow, "sub_with_overflow" => BinOp::SubWithOverflow, _ => BinOp::MulWithOverflow };
            let (v, o) = f.checked(op, x(0), x(1), a[0].1)?; E::New(cx.class(dt), vec![v, o])
        }
        "saturating_add" | "saturating_sub" => {
            let o = if name == "saturating_add" { "+" } else { "-" };
            match f.k(a[0].1) {
                Kind::Num(n, s, _) => { let (lo, hi) = if s { (-(2f64.powi(n as i32 - 1)), 2f64.powi(n as i32 - 1) - 1.0) } else { (0.0, 2f64.powi(n as i32) - 1.0) };
                    call("Math.min", vec![call("Math.max", vec![bin(o, x(0), x(1)), E::Num(lo)]), E::Num(hi)]) }
                Kind::Big(n, s) => call("$satBig", vec![bin(o, x(0), x(1)), num(n), E::Bool(s)]),
                _ => return Ok(None),
            }
        }
        "rotate_left" | "rotate_right" => match f.k(a[0].1) {
            Kind::Num(32, s, _) => { let e = call(if name == "rotate_left" { "$rotl" } else { "$rotr" }, vec![x(0), x(1)]); wrap(e, &Kind::Num(32, s, false)) }
            Kind::Num(n, s, _) => { let m = bin("&", x(1), num(n - 1)); wrap(call("$rotSmall", vec![wrap(x(0), &Kind::Num(n, false, false)), if name == "rotate_left" { m } else { bin("&", bin("-", num(n), m), num(n - 1)) }, num(n)]), &Kind::Num(n, s, false)) }
            Kind::Big(n, s) => wrap(call(if name == "rotate_left" { "$rotlBig" } else { "$rotrBig" }, vec![x(0), x(1), num(n)]), &Kind::Big(n, s)),
            _ => return Ok(None),
        },
        "ctpop" => match f.k(a[0].1) { Kind::Num(n, _, _) => call("$popcnt", vec![wrap(x(0), &Kind::Num(n, false, false))]), Kind::Big(n, _) => call("$popcntBig", vec![x(0), num(n)]), _ => return Ok(None) },
        "ctlz" | "ctlz_nonzero" => match f.k(a[0].1) { Kind::Num(32, ..) => call("Math.clz32", vec![x(0)]), Kind::Num(n, _, _) => bin("-", call("Math.clz32", vec![wrap(x(0), &Kind::Num(n, false, false))]), num(32 - n)), Kind::Big(n, _) => call("$clzBig", vec![x(0), num(n)]), _ => return Ok(None) },
        "cttz" | "cttz_nonzero" => match f.k(a[0].1) { Kind::Num(n, _, _) => call("$ctz", vec![x(0), num(n)]), Kind::Big(n, _) => call("$ctzBig", vec![x(0), num(n)]), _ => return Ok(None) },
        "bswap" | "bitreverse" => match f.k(a[0].1) { Kind::Num(n, s, _) => wrap(call(if name == "bswap" { "$bswap" } else { "$bitrev" }, vec![x(0), num(n)]), &Kind::Num(n, s, false)), Kind::Big(n, s) => wrap(call(if name == "bswap" { "$bswapBig" } else { "$bitrevBig" }, vec![x(0), num(n)]), &Kind::Big(n, s)), _ => return Ok(None) },
        "transmute" | "transmute_unchecked" => { let t = a[0].1; f.transmute(x(0), t, dt)? }
        "size_of_val" => { let t = pointee(0); match f.k(a[0].1) { Kind::Slice(e) => bin("*", mem(x(0), "len"), num(cx.layout(e).size.bytes() as u32)), Kind::Dyn => mem(mem(x(0), "vt"), "$size"), _ => num(cx.layout(t).size.bytes() as u32) } }
        "align_of_val" | "min_align_of_val" => { let t = pointee(0); match f.k(a[0].1) { Kind::Slice(e) => num(cx.layout(e).align.bytes() as u32), Kind::Dyn => mem(mem(x(0), "vt"), "$align"), _ => num(cx.layout(t).align.bytes() as u32) } }
        "vtable_size" => mem(x(0), "$size"), "vtable_align" => mem(x(0), "$align"),
        // (rustc's own printer, as a native build's `type_name` gives: a function is `crate::f`, not `fn() {crate::f}`)
        "type_name" => call("$s", vec![E::Str(rustc_const_eval::util::type_name(cx.tcx, t0.unwrap()))]),
        "variant_count" => num(t0.unwrap().ty_adt_def().map(|a| a.variants().len()).unwrap_or(0) as u32),
        "discriminant_value" => {
            let t = pointee(0);
            let e = match cx.kind(a[0].1) { Kind::RefVal(_) | Kind::Void => x(0), _ => if cx.ind(t) { x(0) } else { deref(x(0)) } };
            match cx.kind(t) {
                Kind::EnumNum => e,
                Kind::EnumOpt { some, .. } => E::Cond(b(bin("!==", e, E::Null)), b(cx.discr(t, some)), b(cx.discr(t, rustc_abi::VariantIdx::from_u32(1 - some.as_u32())))),
                Kind::EnumErr { ok, .. } => E::Cond(b(crate::cg::is_err(e)), b(cx.discr(t, rustc_abi::VariantIdx::from_u32(1 - ok.as_u32()))), b(cx.discr(t, ok))),
                Kind::EnumAny(_) => { let e = f.stable(e); cx.any_discr(t, &e) }
                Kind::EnumClass => mem(e, "$tag"),
                // an enum with one possible variant (`Result<Never, ()>`): that variant's discriminant
                _ if t.is_enum() => match &cx.layout(t).variants { rustc_abi::Variants::Single { index } => cx.discr(t, *index), _ => num(0) },
                _ => num(0),
            }
        }
        "caller_location" => { if let Some(t) = dt.builtin_deref(true) { *cx.loc_ty.borrow_mut() = Some(t); cx.class(t); } let l = f.loc_str(si); call("$mkLoc", vec![l]) }
        "three_way_compare" => call("$cmp", vec![x(0), x(1)]),
        // `TypeId == TypeId` (every `Any` downcast): its words compared as addresses, not as one u128 made from bytes.
        // It only reads them, so a copy of an operand is not needed and a literal one is a module constant.
        "type_id_eq" => {
            let arg = |i: usize| {
                let e = x(i);
                match e {
                    E::Call(f, ref k) if k.is_empty() && matches!(&*f, E::Mem(_, m) if m == "slice") => { let E::Mem(o, _) = *f else { unreachable!() }; *o }
                    E::Arr(ref w) if w.iter().all(|y| matches!(y, E::Call(g, n) if **g == glob("$addr") && n.len() == 1 && n[0].is_lit())) => glob(&cx.hoist(&format!("tid {e:?}"), "TYPEID", e.clone())),
                    e => e,
                }
            };
            call("$tidEq", vec![arg(0), arg(1)])
        }
        "compare_bytes" => call("$memcmp", vec![x(0), x(1), x(2)]),
        "raw_eq" => call("$arrEq", vec![x(0), x(1)]),
        "select_unpredictable" => E::Cond(b(x(0)), b(x(1)), b(x(2))),
        "const_eval_select" => {
            let g = inst.args.types().nth(2).unwrap();
            let ty::FnDef(d, ga) = g.kind() else { return Err("const_eval_select".into()) };
            let i = Instance::expect_resolve(cx.tcx, cx.env, *d, f.inst_args(ga), si.span);
            let ty::Tuple(ts) = a[0].1.kind() else { return Err("const_eval_select".into()) };
            let mut es: Vec<E> = match cx.kind(a[0].1) {
                Kind::Void => vec![], Kind::New(..) => vec![x(0)],
                _ => match x(0) { E::New(_, v) => v, e => ts.iter().enumerate().filter(|(_, t)| !cx.void(*t)).map(|(n, _)| mem(e.clone(), &format!("_{n}"))).collect() },
            };
            if i.def.requires_caller_location(cx.tcx) { es.push(f.loc_str(si)) }
            E::Call(b(glob(&cx.fn_name(i))), es)
        }
        // panics abort here: a panic that reaches catch_unwind is reported as unsupported, not caught
        "catch_unwind" => call("$catchUnwind", vec![x(0), x(1)]),
        n if n.starts_with("atomic_") => {
            let p = deref(x(0));
            match n {
                "atomic_load" => p,
                "atomic_store" => { f.cur.push(S::Assign(p, x(1))); E::Undef }
                "atomic_fence" | "atomic_singlethreadfence" => E::Undef,
                _ => {
                    let old = f.tmp();
                    f.cur.push(S::Assign(E::Var(old), p.clone()));
                    let o = E::Var(old);
                    let t = a[1].1;
                    let new = match n {
                        "atomic_xchg" => x(1),
                        "atomic_xadd" => f.arith(BinOp::Add, o.clone(), x(1), t, t)?, "atomic_xsub" => f.arith(BinOp::Sub, o.clone(), x(1), t, t)?,
                        "atomic_and" => f.arith(BinOp::BitAnd, o.clone(), x(1), t, t)?, "atomic_or" => f.arith(BinOp::BitOr, o.clone(), x(1), t, t)?, "atomic_xor" => f.arith(BinOp::BitXor, o.clone(), x(1), t, t)?,
                        "atomic_cxchg" | "atomic_cxchgweak" => {
                            let ok = f.tmp();
                            let eq = f.arith(BinOp::Eq, o.clone(), x(1), t, t)?;
                            f.cur.push(S::Assign(E::Var(ok), eq));
                            f.cur.push(S::Assign(p, E::Cond(b(E::Var(ok)), b(x(2)), b(o.clone()))));
                            return Ok(Some(E::New(cx.class(dt), vec![o, E::Var(ok)])));
                        }
                        "atomic_umax" | "atomic_max" => call("Math.max", vec![o.clone(), x(1)]), "atomic_umin" | "atomic_min" => call("Math.min", vec![o.clone(), x(1)]),
                        _ => return Err(format!("intrinsic {n}")),
                    };
                    f.cur.push(S::Assign(p, new));
                    o
                }
            }
        }
        // `mul_add`: a * b + c rounded once (rt.js `$fma`, `$fma32`). `fmuladd` may fuse or not; wasm32 has no fused
        // instruction, so there it is a * b + c, rounded twice, and so here
        "fma" | "fmaf64" | "fmaf32" if matches!(f.k(a[0].1), Kind::Num(_, _, true)) => {
            let f32 = matches!(f.k(a[0].1), Kind::Num(32, _, true));
            call(if f32 { "$fma32" } else { "$fma" }, a.iter().map(|x| x.0.clone()).collect())
        }
        "fmuladd" | "fmuladdf64" | "fmuladdf32" if matches!(f.k(a[0].1), Kind::Num(_, _, true)) => {
            let p = E::Bin("*", b(x(0)), b(x(1)));
            if matches!(f.k(a[0].1), Kind::Num(32, _, true)) { call("Math.fround", vec![E::Bin("+", b(call("Math.fround", vec![p])), b(x(2)))]) } else { E::Bin("+", b(p), b(x(2))) }
        }
        n => {
            let base = n.trim_end_matches("f32").trim_end_matches("f64");
            let m = match base {
                "sqrt" => "Math.sqrt", "fabs" | "abs" => "Math.abs", "floor" => "Math.floor", "ceil" => "Math.ceil", "trunc" => "Math.trunc", "round" => "$round", "round_ties_even" => "$roundEven",
                "pow" => "Math.pow", "powi" => "Math.pow", "exp" => "Math.exp", "exp2" => "$exp2", "log" => "Math.log", "log2" => "Math.log2", "log10" => "Math.log10", "sin" => "Math.sin", "cos" => "Math.cos",
                "copysign" => "$copysign", "minnum" | "minimum_number_nsz" => "$fmin", "maxnum" | "maximum_number_nsz" => "$fmax",
                _ => return Ok(None),
            };
            if !matches!(f.k(a[0].1), Kind::Num(_, _, true)) { return Ok(None) }
            let k = f.k(dt);
            wrap(call(m, a.iter().map(|x| x.0.clone()).collect()), &k)
        }
    }))
}

/// Turns an element expression into a reference or pointer of type `t`.
/// a shared reference (`&T`), not `&mut T`
fn shared(t: Ty<'_>) -> bool { matches!(t.kind(), rustc_middle::ty::Ref(_, _, m) if !m.is_mut()) }
pub fn elem_ref<'tcx>(f: &F<'_, 'tcx>, el: E, t: Ty<'tcx>) -> E {
    let cx = f.cx;
    match cx.kind(t) {
        Kind::Void => E::Undef,
        Kind::RefVal(_) | Kind::Slice(_) | Kind::Dyn => el,
        // (an element of a type whose addresses the program uses: where it sits is recorded, docs/STORED.md)
        // (only for `&T`: a `&mut T` may be the place a whole element is written to)
        Kind::Ref(i) if cx.ind(i) && !cx.is_slot(i) => match el { E::Idx(a, k) if f.addressed(i) && shared(t) => call("$slot", vec![*a, *k]), el => el },
        _ => E::Ref(b(el)),
    }
}
