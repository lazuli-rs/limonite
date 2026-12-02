//! Replacements for the std functions listed in overlay.rs. `None` means: compile the real body.
use crate::cg::{F, Pl, R};
use crate::intrinsics::elem_ref;
use crate::js::*;
use crate::rep::Kind;
use rustc_middle::mir::SourceInfo;
use rustc_middle::ty::{self, Instance, Ty};

fn stable(f: &mut F<'_, '_>, e: E) -> E { if matches!(e, E::Var(_) | E::Num(_) | E::Glob(_)) { e } else { let v = f.tmp(); f.cur.push(S::Assign(E::Var(v), e)); E::Var(v) } }
fn empty<'tcx>(f: &F<'_, 'tcx>, t: Ty<'tcx>) -> E { f.cx.array_lit(t, vec![]) }
fn zero<'tcx>(f: &F<'_, 'tcx>, t: Ty<'tcx>) -> E {
    match f.k(t) { Kind::Bool => E::Bool(false), Kind::Num(..) | Kind::EnumNum => num(0), Kind::Big(..) => E::Big("0".into()), Kind::Raw(_) | Kind::EnumOpt { .. } => E::Null,
        Kind::Struct => { let a = f.cx.fields(f.cx.peel(t), rustc_abi::FIRST_VARIANT).into_iter().filter(|x| !f.cx.void(x.1)).map(|x| zero(f, x.1)).collect(); E::New(f.cx.class(f.cx.peel(t)), a) }
        // (an array: a typed array is made zeroed; any other, its elements' zero each, `vec![[0u8; 3]; 2]`)
        Kind::Arr(e, n) => match f.cx.storage(e) { "Array" => call("$repeat", vec![zero(f, e), num(n as u32)]), s => E::New(s.into(), vec![num(n as u32)]) },
        _ => E::Undef }
}
fn ref_is_ptr<'tcx>(cx: &crate::cg::Cx<'tcx>, t: Ty<'tcx>) -> bool { !cx.ind(t) && matches!(cx.kind(Ty::new_imm_ref(cx.tcx, cx.tcx.lifetimes.re_erased, t)), Kind::Ref(_)) }
fn is_usize(t: Option<Ty<'_>>) -> bool { t.is_some_and(|t| t.is_usize()) }
/// The RcInner/ArcInner type of an Rc or Arc, through the pointer inside it (and NonNull's pattern type)
fn rc_inner<'tcx>(cx: &crate::cg::Cx<'tcx>, rc: Ty<'tcx>) -> Option<Ty<'tcx>> {
    let mut t = rc;
    for _ in 0..6 {
        if let ty::Pat(b, _) = t.kind() { t = *b; continue }
        if let Some(p) = t.builtin_deref(true) { return Some(p) }
        t = cx.fields(t, rustc_abi::FIRST_VARIANT).first()?.1;
    }
    None
}
/// An unsized type ending in a trait object (`dyn Fn()`, `RefCell<dyn T>`)
fn dyn_tail<'tcx>(cx: &crate::cg::Cx<'tcx>, t: Ty<'tcx>) -> bool { !cx.sized(t) && matches!(cx.tcx.struct_tail_for_codegen(t, cx.env).kind(), ty::Dynamic(..)) }

pub fn shim<'tcx>(f: &mut F<'_, 'tcx>, key: &'static str, inst: Instance<'tcx>, a: &[(E, Ty<'tcx>)], dt: Ty<'tcx>, si: SourceInfo) -> R<Option<E>> {
    let cx = f.cx;
    let x = |i: usize| a[i].0.clone();
    let t0 = inst.args.types().next();
    let opt = matches!(cx.kind(dt), Kind::EnumOpt { .. });
    let first = |f: &F<'_, 'tcx>, e: E| { let _ = f; E::Ref(b(idx(mem(e, "b"), num(0)))) };
    // the elements of a byte vector may be the text of a String: say so before changing them
    let bytes = t0.is_some_and(|t| cx.storage(t) == "Uint8Array");
    let muta = |e: E| if bytes { mcall(e, "mut", vec![]) } else { e };
    Ok(Some(match key {
        // ------------------------------------------------ Vec storage
        "alloc::raw_vec::RawVec::new_in" => E::New("Vec".into(), vec![empty(f, t0.unwrap()), num(0)]),
        "alloc::raw_vec::RawVec::with_capacity" | "alloc::raw_vec::RawVec::with_capacity_in" | "alloc::raw_vec::RawVec::with_capacity_zeroed" | "alloc::raw_vec::RawVec::with_capacity_zeroed_in" => {
            let t = t0.unwrap(); let z = key.contains("zeroed");
            let bf = match cx.storage(t) {
                "Array" if z && cx.needs_clone(t) => { cx.flag_clone(t); call("$repeat", vec![zero(f, t), x(0)]) }
                "Array" if z => mcall(E::New("Array".into(), vec![x(0)]), "fill", vec![zero(f, t)]),
                "Array" => if x(0) == num(0) { E::Arr(vec![]) } else { E::New("Array".into(), vec![x(0)]) },
                s => E::New(s.into(), vec![x(0)]),
            };
            E::New("Vec".into(), vec![bf, num(0)])
        }
        "alloc::raw_vec::RawVec::ptr" | "alloc::raw_vec::RawVec::non_null" | "alloc::vec::Vec::as_mut_ptr" => first(f, muta(x(0))),
        "alloc::vec::Vec::as_ptr" => first(f, x(0)),
        "alloc::raw_vec::RawVec::capacity" => call("$cap", vec![x(0)]),
        "alloc::raw_vec::RawVec::allocator" => E::Undef,
        // the element size picks RawVec's minimum capacity (zero-sized elements keep the old rule)
        "alloc::raw_vec::RawVec::grow_one" => { let sz = t0.map_or(0, |t| cx.layout(t).size.bytes()); f.cur.push(S::Expr(mcall(x(0), "grow", if sz > 0 { vec![num(sz as u32)] } else { vec![] }))); E::Undef }
        "alloc::raw_vec::RawVec::reserve" | "alloc::raw_vec::RawVec::reserve_exact" => {
            let sz = t0.map_or(0, |t| cx.layout(t).size.bytes());
            let mut args = vec![x(1), x(2), num(sz as u32)];
            if key.ends_with("exact") { args.push(E::Bool(true)) }
            f.cur.push(S::Expr(mcall(x(0), "reserve", args))); E::Undef
        }
        // Result<(), TryReserveError>: Ok(()) or Err(CapacityOverflow)
        "alloc::raw_vec::RawVec::try_reserve" | "alloc::raw_vec::RawVec::try_reserve_exact" | "alloc::raw_vec::RawVecInner::try_reserve" | "alloc::raw_vec::RawVecInner::try_reserve_exact" => {
            let (Kind::EnumClass, ty::Adt(_, ra)) = (cx.kind(dt), dt.kind()) else { return Ok(None) };
            let err = ra.type_at(1);
            let fs = cx.fields(err, rustc_abi::FIRST_VARIANT);
            let Some(kt) = fs.first().map(|f| f.1) else { return Ok(None) };
            // CapacityOverflow: a class's first variant, or the null of an Option-like enum
            let kind_v = match cx.kind(kt) { Kind::EnumClass => cx.make_variant(kt, rustc_abi::FIRST_VARIANT, vec![]), Kind::EnumOpt { some, .. } if some != rustc_abi::FIRST_VARIANT => E::Null, _ => return Ok(None) };
            let err_v = match cx.kind(err) { Kind::New(..) => kind_v, Kind::Struct => E::New(cx.class(err), vec![kind_v]), _ => return Ok(None) };
            // RawVecInner has the element's Layout, not its type
            let sz = if key.contains("Inner") { mem(x(3), "size") } else { num(t0.map_or(0, |t| cx.layout(t).size.bytes()) as u32) };
            let mut args = vec![x(1), x(2), sz];
            if key.ends_with("exact") { args.push(E::Bool(true)) }
            let ok = mcall(x(0), "tryReserve", args);
            E::Cond(b(ok), b(cx.make_variant(dt, rustc_abi::FIRST_VARIANT, vec![])), b(cx.make_variant(dt, rustc_abi::VariantIdx::from_u32(1), vec![err_v])))
        }
        "alloc::raw_vec::RawVec::shrink_to_fit" => { f.cur.push(S::Expr(mcall(x(0), "shrink", vec![x(1)]))); E::Undef }
        "alloc::raw_vec::RawVec::from_raw_parts_in" | "alloc::raw_vec::RawVec::from_nonnull_in" => call("$vecFrom", vec![x(0), x(1)]),
        "alloc::raw_vec::RawVec::into_box" => E::New("Slice".into(), vec![mem(x(0), "b"), num(0), x(1)]),
        "<alloc::raw_vec::RawVec as Drop>::drop" => E::Undef,
        // ------------------------------------------------ Rc counts (rcfree.rs)
        "alloc::rcs::rc::limonite_counted" => E::Bool(!cx.rc_uncounted(t0.unwrap(), None)),
        // ------------------------------------------------ Vec and slices
        "alloc::vec::Vec::as_slice" | "<alloc::vec::Vec as Deref>::deref" => x(0),
        "alloc::vec::Vec::as_mut_slice" | "<alloc::vec::Vec as DerefMut>::deref_mut" => muta(x(0)),
        // elements over 1 KiB start at capacity 1, not 4: only then does push need the size
        "alloc::vec::Vec::push" if !cx.void(t0.unwrap()) => { let sz = cx.layout(t0.unwrap()).size.bytes(); f.cur.push(S::Expr(mcall(x(0), "push", if sz > 1024 { vec![x(1), num(sz as u32)] } else { vec![x(1)] }))); E::Undef }
        "alloc::vec::Vec::pop" if opt => mcall(x(0), "pop", vec![]),
        "alloc::vec::Vec::clear" => {
            let t = t0.unwrap();
            let v = stable(f, x(0));
            if cx.drop_matters(t) {
                let s = f.tmp();
                f.cur.push(S::Assign(E::Var(s), E::New("Slice".into(), vec![mem(v.clone(), "b"), num(0), mem(v.clone(), "len")])));
                f.cur.push(S::Assign(mem(v, "len"), num(0)));
                let g = cx.fn_name(Instance::resolve_drop_glue(cx.tcx, Ty::new_slice(cx.tcx, t)));
                f.cur.push(S::Expr(call(&g, vec![E::Var(s)])));
            } else { f.cur.push(S::Assign(mem(v, "len"), num(0))) }
            E::Undef
        }
        "<alloc::vec::Vec as Index>::index" | "<alloc::vec::Vec as IndexMut>::index_mut" | "<[] as Index>::index" | "<[] as IndexMut>::index_mut" => {
            if !is_usize(inst.args.types().find(|t| t.is_usize()).filter(|_| inst.args.types().nth(1).is_some_and(|t| t.is_usize()))) { return Ok(None) }
            let recv = if key.contains("IndexMut") { muta(x(0)) } else { x(0) };
            let s = stable(f, recv); let i = stable(f, x(1));
            let l = f.loc_str(si);
            f.cur.push(S::Check(bin(">=", i.clone(), mem(s.clone(), "len")), call("$oob", vec![i.clone(), mem(s.clone(), "len"), l])));
            let el = if key.contains("Vec") { idx(mem(s, "b"), i) } else { idx(mem(s.clone(), "b"), bin("+", mem(s, "o"), i)) };
            elem_ref(f, el, dt)
        }
        "[]::get" | "[]::get_mut" if opt && is_usize(inst.args.types().nth(1)) => {
            let s = stable(f, x(0)); let i = stable(f, x(1));
            let Kind::EnumOpt { ty, .. } = cx.kind(dt) else { return Ok(None) };
            let el = elem_ref(f, idx(mem(s.clone(), "b"), bin("+", mem(s.clone(), "o"), i.clone())), ty);
            E::Cond(b(bin("<", i, mem(s, "len"))), b(el), b(E::Null))
        }
        // std compares element addresses obtained from references; any pivot is correct
        "core::slice::sort::shared::pivot::choose_pivot" => bin(">>>", mem(x(0), "len"), num(1)),
        "[]::swap" => { let l = f.loc_str(si); f.cur.push(S::Expr(mcall(x(0), "swap", vec![x(1), x(2), l]))); E::Undef }
        "core::slice::iter::Iter::new" | "core::slice::iter::IterMut::new" => mcall(x(0), "iter", vec![]),
        "<core::slice::iter::Iter as ExactSizeIterator>::len" if !cx.void(t0.unwrap()) => { let it = stable(f, x(0)); bin("-", mem(it.clone(), "e"), mem(it, "i")) }
        // `&T` is the element itself, unless T is one whose references are pointers (a union kept as its field)
        // (`nextSlot`: the element, with where it sits recorded, for a type whose addresses the program uses, docs/STORED.md)
        "<core::slice::iter::Iter as Iterator>::next" if opt => mcall(x(0), if ref_is_ptr(cx, t0.unwrap()) { "nextPtr" } else if f.addressed(t0.unwrap()) && cx.ind(t0.unwrap()) { "nextSlot" } else { "next" }, vec![]),
        "<core::slice::iter::Iter as DoubleEndedIterator>::next_back" if opt => mcall(x(0), if ref_is_ptr(cx, t0.unwrap()) { "nextBackPtr" } else if f.addressed(t0.unwrap()) && cx.ind(t0.unwrap()) { "nextBackSlot" } else { "nextBack" }, vec![]),
        "<core::slice::iter::IterMut as Iterator>::next" if opt => mcall(x(0), if cx.ind(t0.unwrap()) { "next" } else { "nextPtr" }, vec![]),
        "<core::slice::iter::IterMut as DoubleEndedIterator>::next_back" if opt => mcall(x(0), if cx.ind(t0.unwrap()) { "nextBack" } else { "nextBackPtr" }, vec![]),
        // ------------------------------------------------ moving out
        "<alloc::vec::Vec as IntoIterator>::into_iter" => mcall(x(0), "iter", vec![]),
        "<[T; N] as IntoIterator>::into_iter" => { let ty::Array(_, n) = a[0].1.kind() else { return Ok(None) }; let n = n.try_to_target_usize(cx.tcx).unwrap_or(0); mcall(E::New("Slice".into(), vec![x(0), num(0), num(n as u32)]), "iter", vec![]) }
        "<alloc::vec::into_iter::IntoIter as Iterator>::next" | "<core::array::iter::IntoIter as Iterator>::next" if opt => mcall(x(0), "next", vec![]),
        "<alloc::vec::into_iter::IntoIter as DoubleEndedIterator>::next_back" | "<core::array::iter::IntoIter as DoubleEndedIterator>::next_back" if opt => mcall(x(0), "nextBack", vec![]),
        "<alloc::vec::into_iter::IntoIter as Iterator>::next" | "<core::array::iter::IntoIter as Iterator>::next" => {
            // Option<T> is an object here
            let ad = dt.ty_adt_def().ok_or("option")?; let _ = ad;
            let it = stable(f, x(0));
            let t = t0.unwrap();
            let some = cx.make_variant(dt, rustc_abi::VariantIdx::from_u32(1), if cx.void(t) { vec![] } else { vec![idx(mem(it.clone(), "b"), call("$postinc", vec![mem(it.clone(), "i")]))] });
            let none = cx.make_variant(dt, rustc_abi::VariantIdx::from_u32(0), vec![]);
            // zero-sized elements (`Vec<()>`): Option<()> is a number; only the position moves
            if matches!(cx.kind(dt), Kind::EnumNum) && cx.void(t) { return Ok(Some(E::Cond(b(call("$step", vec![it])), b(cx.discr(dt, rustc_abi::VariantIdx::from_u32(1))), b(cx.discr(dt, rustc_abi::VariantIdx::from_u32(0)))))) }
            if !matches!(cx.kind(dt), Kind::EnumClass) { return Err("iterator over nothing".into()) }
            E::Cond(b(bin("<", mem(it.clone(), "i"), mem(it, "e"))), b(some), b(none))
        }
        "<alloc::vec::into_iter::IntoIter as Iterator>::size_hint" | "<core::array::iter::IntoIter as Iterator>::size_hint" if matches!(cx.kind(dt), Kind::Struct) => {
            let it = stable(f, x(0)); let n = bin("-", mem(it.clone(), "e"), mem(it, "i")); E::New(cx.class(dt), vec![n.clone(), n])
        }
        "core::array::iter::IntoIter::new_unchecked" => { let r = stable(f, x(1)); call("$arrIter", vec![x(0), mem(r.clone(), "start"), mem(r, "end")]) }
        "<core::array::iter::IntoIter as Clone>::clone" if !cx.needs_clone(t0.unwrap()) => mcall(x(0), "$clone", vec![]),
        "<core::array::iter::IntoIter as ExactSizeIterator>::len" => { let it = stable(f, x(0)); bin("-", mem(it.clone(), "e"), mem(it, "i")) }
        "[]::rotate_left" => { let l = f.loc_str(si); f.cur.push(S::Expr(call("$rotate", vec![x(0), x(1), l]))); E::Undef }
        "[]::rotate_right" => { let l = f.loc_str(si); let v = stable(f, x(0)); f.cur.push(S::Expr(call("$rotate", vec![v.clone(), bin("-", mem(v, "len"), x(1)), l]))); E::Undef }
        "core::array::iter::IntoIter::as_slice" | "alloc::vec::into_iter::IntoIter::as_slice" => { let it = stable(f, x(0)); E::New("Slice".into(), vec![mem(it.clone(), "b"), mem(it.clone(), "i"), bin("-", mem(it.clone(), "e"), mem(it, "i"))]) }
        "alloc::vec::into_iter::IntoIter::forget_allocation_drop_remaining" | "<alloc::vec::into_iter::IntoIter as Drop>::drop" | "<core::array::iter::IntoIter as Drop>::drop" => {
            let t = t0.unwrap();
            let it = stable(f, x(0));
            if cx.drop_matters(t) {
                let g = cx.fn_name(Instance::resolve_drop_glue(cx.tcx, Ty::new_slice(cx.tcx, t)));
                f.cur.push(S::Expr(call(&g, vec![E::New("Slice".into(), vec![mem(it.clone(), "b"), mem(it.clone(), "i"), bin("-", mem(it.clone(), "e"), mem(it.clone(), "i"))])])));
            }
            f.cur.push(S::Assign(mem(it.clone(), "i"), mem(it, "e")));
            E::Undef
        }
        "alloc::vec::into_iter::IntoIter::forget_remaining_elements" => { let it = stable(f, x(0)); f.cur.push(S::Assign(mem(it.clone(), "i"), mem(it, "e"))); E::Undef }
        // ------------------------------------------------ text
        "<alloc::string::String as From>::from" | "<str as ToOwned>::to_owned" | "<str as SpecToString>::spec_to_string" | "<alloc::string::String as Clone>::clone" | "[]::to_vec"
            if matches!(cx.kind(dt), Kind::Vec(e) if cx.storage(e) != "Array") || matches!(f.k(dt), Kind::Vec(e) if cx.storage(e) != "Array") && matches!(cx.kind(a[0].1), Kind::Slice(_) | Kind::Ref(_)) => call("$owned", vec![x(0)]),
        // ASCII text is changed directly; anything else goes through std's tables
        "str::to_lowercase" | "str::to_uppercase" => { let v = stable(f, x(0)); let full = call(&cx.fn_name(inst), vec![v.clone()]); E::Cond(b(call("$ascii", vec![v.clone()])), b(call(if key.ends_with("lowercase") { "$lower" } else { "$upper" }, vec![v])), b(full)) }
        // ------------------------------------------------ searching text: JS's own search, for a &str or char pattern
        // (text is JS text underneath, rt.js Text, and well-formed, so a match of UTF-8 bytes is a match of UTF-16
        // units; any other pattern, a closure or a set of chars, compiles std's body)
        "str::contains" | "str::starts_with" | "str::ends_with" | "str::replace" | "str::replacen" => {
            let Some(p) = t0.and_then(|t| match t.kind() { ty::Char => Some(call("$char", vec![x(1)])), ty::Ref(_, s, _) if s.is_str() => Some(call("$str", vec![x(1)])), _ => None }) else { return Ok(None) };
            let s = call("$str", vec![x(0)]);
            match key {
                "str::contains" => mcall(s, "includes", vec![p]),
                "str::starts_with" => mcall(s, "startsWith", vec![p]),
                "str::ends_with" => mcall(s, "endsWith", vec![p]),
                "str::replace" => call("$replaceText", vec![s, p, call("$str", vec![x(2)]), num(u32::MAX)]),
                _ => call("$replaceText", vec![s, p, call("$str", vec![x(2)]), x(3)]),
            }
        }
        "alloc::string::String::new" => E::New("Text".into(), vec![E::Str(String::new())]),
        "alloc::string::String::with_capacity" => E::New("Text".into(), vec![E::Str(String::new()), x(0)]),
        "alloc::string::String::reserve" => { f.cur.push(S::Expr(call("$reserve", vec![x(0), x(1)]))); E::Undef }
        "alloc::string::String::push_str" => { f.cur.push(S::Expr(call("$pushStr", vec![x(0), x(1)]))); E::Undef }
        "alloc::string::String::push" => { f.cur.push(S::Expr(call("$pushChar", vec![x(0), x(1)]))); E::Undef }
        // ------------------------------------------------ a..=b: a JS number can count past the end without wrapping
        "<core::ops::range::RangeInclusive as Iterator>::next" if opt && matches!(f.k(t0.unwrap()), Kind::Num(_, _, false)) && !t0.unwrap().is_char() => {
            let r = stable(f, x(0));
            E::Cond(b(bin("<=", mem(r.clone(), "start"), mem(r.clone(), "end"))), b(call("$postinc", vec![mem(r, "start")])), b(E::Null))
        }
        // writes to std's stdout/stderr (io::stdout(), and everything std itself prints): text to the console
        "<std::sys::stdio::unsupported::Stdout as Write>::write" | "<std::sys::stdio::unsupported::Stderr as Write>::write" => {
            let s = stable(f, x(1));
            f.cur.push(S::Expr(call(if key.contains("Stdout") { "$writeOut" } else { "$writeErr" }, vec![s.clone()])));
            // io::Result<usize>: Ok(len)
            match cx.kind(dt) { Kind::EnumClass | Kind::EnumErr { .. } => cx.variant_value(dt, rustc_abi::FIRST_VARIANT, vec![mem(s, "len")])?, _ => return Ok(None) }
        }
        // the clocks std has no implementation of on this target: Instant and SystemTime (through patch-std.py's
        // limonite_system_now) both the time origin plus performance.now(), as a Duration since the Unix epoch
        "std::sys::time::unsupported::Instant::now" | "std::sys::time::unsupported::limonite_system_now" => {
            let mut d = dt;
            while let Kind::New(_, i) = cx.kind(d) { d = i }
            if !matches!(cx.kind(d), Kind::Struct) { return Ok(None) }
            call("$now", vec![glob(&cx.class(cx.peel(d)))])
        }
        // thread::sleep(Duration): whole seconds (a u64) and nanoseconds
        "std::sys::thread::unsupported::sleep" => {
            let d = cx.peel(a[0].1);
            let fs = cx.fields(d, rustc_abi::FIRST_VARIANT);
            let [(secs, st), (nanos, nt)] = fs.as_slice() else { return Ok(None) };
            let mut nt = *nt;
            while let Kind::New(_, i) = cx.kind(nt) { nt = i }
            if !matches!(cx.kind(*st), Kind::Big(..)) || !matches!(cx.kind(nt), Kind::Num(..)) { return Ok(None) }
            let v = stable(f, x(0));
            f.cur.push(S::Expr(call("$sleep", vec![mem(v.clone(), secs), mem(v, nanos)])));
            E::Undef
        }
        // `ptr::swap_nonoverlapping` (slice::swap_with_slice): std swaps bytes in chunks, which objects do not have;
        // here element by element
        "core::ptr::swap_nonoverlapping" => {
            let t = t0.ok_or("swap_nonoverlapping type")?;
            if cx.void(t) { return Ok(Some(E::Undef)) }
            cx.flag_raw(t);
            f.cur.push(S::Expr(call("$swapN", vec![x(0), x(1), x(2), num(cx.layout(t).size.bytes() as u32)])));
            E::Undef
        }
        // environment variables (patch-std.py): process.env where the host has one (Node, Bun, Deno), else none
        "std::sys::env::unsupported::limonite_env_all" => call("$text", vec![call("$envAll", vec![])]),
        "std::sys::env::unsupported::limonite_env_get" => {
            let v = stable(f, call("$envGet", vec![call("$str", vec![x(0)])]));
            if !opt { return Err("env value as an Option".into()) }
            E::Cond(b(E::Bin("===", b(v.clone()), b(E::Null))), b(E::Null), b(call("$text", vec![v])))
        }
        "std::sys::env::unsupported::limonite_env_set" => {
            let v = stable(f, x(1));
            if !matches!(cx.kind(a[1].1), Kind::EnumOpt { .. }) { return Err("env value as an Option".into()) }
            call("$envSet", vec![call("$str", vec![x(0)]), E::Cond(b(E::Bin("===", b(v.clone()), b(E::Null))), b(E::Null), b(call("$str", vec![v])))])
        }
        // getrandom 0.1/0.2: fill the slice from crypto.getRandomValues, and succeed
        "getrandom::getrandom" => {
            let s = stable(f, x(0));
            f.cur.push(S::Expr(call("$fillRandom", vec![E::New("Elem".into(), vec![mem(s.clone(), "b"), mem(s.clone(), "o")]), mem(s, "len")])));
            match cx.kind(dt) { Kind::EnumOpt { some, .. } if some.as_usize() != 0 => E::Null, Kind::EnumNum => cx.discr(dt, rustc_abi::FIRST_VARIANT), Kind::EnumClass => cx.make_variant(dt, rustc_abi::FIRST_VARIANT, vec![]), _ => return Ok(None) }
        }
        // Rc/Arc::new_uninit: the counts and a value with nothing in it yet, to be written through the pointer
        k if (k.ends_with("Arc::new_uninit") || k.ends_with("Rc::new_uninit") || k.ends_with("Arc::new_uninit_in") || k.ends_with("Rc::new_uninit_in")) && t0.is_some_and(|t| cx.sized(t)) => {
            // the RcInner/ArcInner type, through the pointer inside Rc/Arc (and NonNull's pattern type)
            let inner = rc_inner(cx, dt).ok_or("Rc/Arc inner type")?;
            cx.flag(inner, |c| c.raw = true);
            let fs: Vec<E> = cx.fields(inner, rustc_abi::FIRST_VARIANT).into_iter().filter(|f| !cx.void(f.1)).map(|(n, ft)| if n == "strong" || n == "weak" { num(1) } else { cx.blank(ft) }).collect();
            E::New(cx.class(inner), fs)
        }
        // Rc/Arc::as_ptr and from_raw_in (into_raw, from_raw, increment/decrement_strong_count). std finds the counts by
        // subtracting the value's offset; here the pointer to the value remembers the block it lives in.
        k if (k.ends_with("Arc::as_ptr") || k.ends_with("Rc::as_ptr")) && t0.is_some_and(|t| cx.sized(t)) => {
            let t = t0.unwrap();
            let inner = match cx.kind(a[0].1) { Kind::RefVal(_) => x(0), _ => deref(x(0)) };
            let field = if k.ends_with("Arc::as_ptr") { "data" } else { "value" };
            // a zero-sized value has nothing to point at; its pointer still knows its block, for from_raw
            if cx.void(t) { E::New("ZstIn".into(), vec![inner]) } else { call(if cx.ind(t) { "$first" } else { "$field" }, vec![inner, E::Str(field.into())]) }
        }
        k if (k.ends_with("Arc::from_raw_in") || k.ends_with("Rc::from_raw_in")) && t0.is_some_and(|t| cx.sized(t)) => call("$container", vec![x(0)]),
        // the same for a trait object (`Rc<dyn Fn()>`, `Arc<RefCell<dyn T>>`): std moves the value's pointer back by the
        // value's offset, which a pointer to an object cannot do; the pointer as_ptr gave knows its block instead
        k if k.ends_with("::as_ptr") && (k.contains("Arc::") || k.contains("Rc::") || k.contains("Weak::")) && t0.is_some_and(|t| dyn_tail(cx, t)) => {
            let t = t0.unwrap();
            let inner = rc_inner(cx, a[0].1.builtin_deref(true).unwrap_or(a[0].1)).ok_or("Rc/Arc inner type")?;
            let block = stable(f, match cx.kind(a[0].1) { Kind::RefVal(_) => x(0), _ => deref(x(0)) });
            let field = if k.contains("arc::") || k.contains("sync::") { "data" } else { "value" };
            let i = cx.fields(inner, rustc_abi::FIRST_VARIANT).iter().position(|f| f.0 == field).ok_or("Rc/Arc value field")?;
            let tail = f.field(&Pl { e: block.clone(), ty: inner, variant: None }, rustc_abi::FieldIdx::from_usize(i), t)?;
            let raw = call("$dynRaw", vec![tail, mem(block.clone(), "p")]);
            // a Weak that never had a block (`Weak::new()`, unsized) gives its dangling pointer back as it is
            if k.contains("Weak::") { E::Cond(b(bin("===", call("$addrOf", vec![mem(block.clone(), "p")]), num(u32::MAX))), b(block), b(raw)) } else { raw }
        }
        k if k.ends_with("::from_raw_in") && (k.contains("Arc::") || k.contains("Rc::") || k.contains("Weak::")) && t0.is_some_and(|t| dyn_tail(cx, t)) => call("$dynInner", vec![x(0)]),
        // a slice or str: its array knows the block it ends (`$tail`), whatever the elements' size
        // (a Weak's too: a dangling one, unsized from `Weak::<[T; N]>::new()`, has already stopped in as_ptr)
        k if k.ends_with("::from_raw_in") && (k.contains("Arc::") || k.contains("Rc::") || k.contains("Weak::")) && matches!(cx.kind(a[0].1), Kind::Slice(_)) => call("$owner", vec![x(0)]),
        k if k.contains("Weak::") && (k.ends_with("::as_ptr") || k.ends_with("::from_raw_in")) => return Ok(None),
        // libtest's entry points: the runner is in the runtime ($testMain)
        "test::test_main_env_args_abort" | "test::test_main_env_args" | "test::test_main_static" | "test::test_main_static_abort" => call("$testMain", vec![x(0)]),
        // Box<dyn T> into Rc/Arc<dyn T>: the new inner block holds the box's object, which moves (std copies its bytes)
        k if k.ends_with("::from_box_in") => {
            if !matches!(cx.kind(cx.peel(a[0].1)), Kind::Dyn) { return Ok(None) }
            let s = stable(f, x(0));
            let value = if k.contains("Arc::") { "data" } else { "value" };
            E::New("Dyn".into(), vec![E::Obj(vec![("strong".into(), num(1)), ("weak".into(), num(1)), (value.into(), call("$dynVal", vec![s.clone()]))]), mem(s, "vt")])
        }
        k if k.ends_with("::allocate_for_slice") || k.ends_with("::allocate_for_slice_in") || k.ends_with("::allocate_for_ptr") || k.ends_with("::allocate_for_ptr_in") => {
            let inner = dt.builtin_deref(true).ok_or("rc slice")?;
            let fs = cx.fields(inner, rustc_abi::FIRST_VARIANT);
            let by_ptr = k.contains("for_ptr");
            // for a pointer, only slices and str: the length is in the pointer
            let el = if by_ptr { match cx.kind(a[0].1) { Kind::Slice(e) => e, _ => return Ok(None) } } else { t0.unwrap() };
            let n = stable(f, if by_ptr { mem(x(0), "len") } else { x(0) });
            let store = match cx.storage(el) { "Array" => E::New("Array".into(), vec![n]), s => E::New(s.into(), vec![n]) };
            let last = fs.len() - 1;
            E::Obj(fs.iter().enumerate().filter(|(i, f)| *i == last || !cx.void(f.1)).map(|(i, f)| (f.0.clone(), if i == last { store.clone() } else { num(1) })).collect()) // both counts start at 1, as allocate_for_layout sets them
        }
        // ------------------------------------------------ Box
        "alloc::boxed::Box::new" | "alloc::boxed::box_new" | "alloc::boxed::Box::new_in" => {
            let t = t0.unwrap();
            if cx.void(t) { E::Undef } else if cx.ind(t) { x(0) } else { E::New("Cell".into(), vec![x(0)]) }
        }
        "alloc::boxed::Box::new_uninit" | "alloc::boxed::Box::new_uninit_in" => {
            let t = t0.unwrap();
            if cx.void(t) { E::Undef } else if cx.ind(t) { cx.blank_box(t) } else { E::New("Cell".into(), vec![]) }
        }
        // ------------------------------------------------ formatting
        "core::fmt::rt::Argument::new_display" | "core::fmt::rt::Argument::new_debug" | "core::fmt::rt::Argument::new_lower_hex" | "core::fmt::rt::Argument::new_upper_hex"
        | "core::fmt::rt::Argument::new_binary" | "core::fmt::rt::Argument::new_octal" | "core::fmt::rt::Argument::new_lower_exp" | "core::fmt::rt::Argument::new_upper_exp" | "core::fmt::rt::Argument::new_pointer" => {
            let t = t0.unwrap();
            let (tr, m) = match key.rsplit("new_").next().unwrap() { "display" => ("Display", 0), "debug" => ("Debug", 1), "lower_hex" => ("LowerHex", 2), "upper_hex" => ("UpperHex", 2), "binary" => ("Binary", 2), "octal" => ("Octal", 2), "lower_exp" => ("LowerExp", 2), "upper_exp" => ("UpperExp", 2), _ => ("Pointer", 2) };
            // (through references kept as their value only: a `&mut i32` is a pointer, its `$v` the number)
            let (mut inner, mut as_value) = (t, true);
            while let ty::Ref(_, i, _) = inner.kind() { if !matches!(cx.kind(inner), Kind::RefVal(_) | Kind::Slice(_)) { as_value = false } inner = *i }
            let by_val = as_value && (t == inner || matches!(cx.kind(a[0].1), Kind::RefVal(_) | Kind::Slice(_)));
            let now = if !by_val || m > 1 { None } else {
                match inner.kind() {
                    ty::Int(_) | ty::Uint(_) | ty::Bool => Some(FmtKind::Plain),
                    ty::Str if m == 0 => Some(FmtKind::Str), ty::Char if m == 0 => Some(FmtKind::Char),
                    ty::Float(w) if m == 0 => Some(if w.bit_width() == 32 { FmtKind::F32 } else { FmtKind::F64 }),
                    ty::Adt(ad, _) if m == 0 && crate::overlay::path(cx.tcx, ad.did()) == "alloc::string::String" => Some(FmtKind::Str),
                    _ => None,
                }
            };
            let sym = rustc_span::Symbol::intern(tr);
            let td = cx.tcx.get_diagnostic_item(sym).or_else(|| fmt_trait(cx.tcx, tr)).ok_or_else(|| format!("no trait {tr}"))?;
            let m = cx.tcx.associated_items(td).in_definition_order().find(|i| i.is_fn()).ok_or("fmt method")?.def_id;
            let args = cx.tcx.mk_args(&[t.into()]);
            let i = Instance::resolve_for_fn_ptr(cx.tcx, cx.env, m, args).ok_or("fmt impl")?;
            f.cx.need_formatter(i);
            let mut g = glob(&cx.fn_name(i));
            if cx.void(a[0].1) { g = call("$vtVoid", vec![g]) }
            E::FmtArg(now, b(x(0)), b(g))
        }
        "core::fmt::rt::Argument::from_usize" => x(0),
        "core::fmt::Arguments::new" => match x(0) {
            // formatted inside `$fmtTry` (printed as the template tagged `$f`, tree.rs): a Display that returns Err stops
            // the formatting, and the Arguments become a failure with the text before it, which core::fmt::write writes
            // and gives back as Err (rt.js `$f`, `$fmtTo`; js.rs `simp` drops the try where nothing in it can fail)
            E::Glob(g) => {
                let by = cx.byte_data(&g).ok_or("format template")?;
                let ps = decode_template(&by)?;
                let args = ps.iter().any(|p| matches!(p, crate::js::Piece::Arg { .. }));
                let fm = E::Fmt(ps, b(x(1)));
                if args { call("$fmtTry", vec![fm]) } else { fm }
            }
            _ => return Err("format template is not a constant".into()),
        },
        // `format_args!("literal")` stays the &str itself, so `as_str()` can give it back; formatted ones are JS strings
        "core::fmt::Arguments::from_str" | "core::fmt::Arguments::from_str_nonconst" => x(0),
        "core::fmt::Arguments::as_str" => call("$argsStr", vec![x(0)]),
        "core::fmt::Arguments::as_statically_known_str" => E::Null,
        "core::fmt::Arguments::estimated_capacity" => num(0),
        "std::io::stdio::_print" => { f.cur.push(S::Expr(call("$print", vec![x(0)]))); E::Undef }
        "std::io::stdio::_eprint" | "std::io::stdio::attempt_print_to_stderr" => { f.cur.push(S::Expr(call("$eprint", vec![x(0)]))); E::Undef }
        "alloc::fmt::format" | "alloc::fmt::format::format_inner" => call("$string", vec![x(0)]),
        "core::fmt::write" => {
            let m = fmt_trait(cx.tcx, "Write").and_then(|t| cx.tcx.associated_items(t).in_definition_order().find(|i| i.name().as_str() == "write_str").map(|i| i.def_id)).ok_or("fmt::Write")?;
            // Arguments whose formatting failed (see Arguments::new): write writes the text before the failure, then
            // returns Err, as core::fmt::write does (rt.js `$fmtTo`)
            let Kind::EnumNum = cx.kind(dt) else { return Err(format!("fmt::Result as {:?}", cx.kind(dt))) };
            call("$fmtTo", vec![x(0), E::Str(cx.method(m)), x(1), cx.discr(dt, rustc_abi::VariantIdx::from_usize(1))])
        }
        "<str as PartialEq>::eq" | "<alloc::string::String as PartialEq>::eq" => { if matches!(cx.kind(a[1].1), Kind::Slice(_)) || matches!(cx.kind(a[1].1), Kind::Ref(_)) { call("$streq", vec![x(0), x(1)]) } else { return Ok(None) } }
        // ------------------------------------------------ panics
        "core::panicking::panic" | "core::panicking::panic_nounwind" | "core::option::expect_failed" | "core::panicking::panic_str_2015" => { let l = f.loc_str(si); call("$panic", vec![call("$str", vec![x(0)]), l]) }
        "core::panicking::panic_fmt" => { let l = f.loc_str(si); call("$panic", vec![x(0), l]) }
        // std's panic with any payload (`panic!("lit")` in editions before 2021, and panic_any): a text payload is the
        // message, anything else prints as std prints it
        "std::panicking::begin_panic" | "std::panic::panic_any" => {
            let l = f.loc_str(si);
            let m = if t0.is_some_and(|t| cx.is_text(t)) { call("$str", vec![x(0)]) } else { E::Str("Box<dyn Any>".into()) };
            call("$panic", vec![m, l])
        }
        "core::panicking::panic_bounds_check" => { let l = f.loc_str(si); call("$oob", vec![x(0), x(1), l]) }
        "core::option::unwrap_failed" => { let l = f.loc_str(si); call("$panic", vec![E::Str("called `Option::unwrap()` on a `None` value".into()), l]) }
        "core::result::unwrap_failed" => {
            let l = f.loc_str(si);
            let t = a[1].1;
            let td = fmt_trait(cx.tcx, "Debug").ok_or("Debug")?;
            let m = cx.tcx.associated_items(td).in_definition_order().find(|i| i.is_fn()).ok_or("fmt method")?.def_id;
            let rt = Ty::new_imm_ref(cx.tcx, cx.tcx.lifetimes.re_erased, t);
            let i = Instance::resolve_for_fn_ptr(cx.tcx, cx.env, m, cx.tcx.mk_args(&[t.into()])).ok_or("fmt impl")?;
            cx.need_formatter(i);
            let mut g = glob(&cx.fn_name(i));
            let v = match cx.kind(rt) { Kind::Void => { g = call("$vtVoid", vec![g]); E::Undef } Kind::RefVal(_) => x(1), _ if cx.ind(t) => x(1), _ => E::New("Cell".into(), vec![x(1)]) };
            call("$panic", vec![E::Tmpl(vec![Part::Ex(call("$str", vec![x(0)])), Part::Lit(": ".into()), Part::Ex(call("$show", vec![v, g]))]), l])
        }
        "std::sys::random::hashmap_random_keys" => { let v = f.tmp(); f.cur.push(S::Assign(E::Var(v), call("$seeds", vec![]))); E::New(cx.class(dt), vec![idx(E::Var(v), num(0)), idx(E::Var(v), num(1))]) }
        "std::process::exit" => call("$exit", vec![x(0)]),
        "std::process::abort" => call("$abort", vec![]),
        // ------------------------------------------------ raw allocation
        // the global allocator, and std's System allocator (on wasm, std::sys::alloc::wasm; std uses it directly for
        // its thread-local destructor list)
        "alloc::alloc::alloc" | "alloc::alloc::alloc_zeroed" | "std::sys::alloc::wasm::alloc" | "std::sys::alloc::wasm::alloc_zeroed" => call("$alloc", vec![mem(x(0), "size")]),
        "alloc::alloc::dealloc" | "std::sys::alloc::wasm::dealloc" => { f.cur.push(S::Expr(call("$dealloc", vec![x(0)]))); E::Undef }
        "<alloc::alloc::Global as Allocator>::deallocate" => { f.cur.push(S::Expr(call("$dealloc", vec![x(1)]))); E::Undef }
        "std::sys::alloc::wasm::realloc" => call("$realloc", vec![x(0), mem(x(1), "size"), x(2)]),
        // a new block with the old contents (bytes and any objects stored in them)
        "alloc::alloc::realloc" | "alloc::alloc::realloc_nonnull" => call("$realloc", vec![x(0), mem(x(1), "size"), x(2)]),
        "alloc::alloc::dealloc_nonnull" => { f.cur.push(S::Expr(call("$dealloc", vec![x(0)]))); E::Undef }
        "<alloc::alloc::Global as Allocator>::allocate" | "<alloc::alloc::Global as Allocator>::allocate_zeroed" => { let n = stable(f, mem(a.last().unwrap().0.clone(), "size")); call("$slice", vec![call("$alloc", vec![n.clone()]), n]) }
        _ => return Ok(None),
    }))
}
pub fn fmt_trait(tcx: ty::TyCtxt<'_>, name: &str) -> Option<rustc_hir::def_id::DefId> {
    tcx.all_traits_including_private().find(|d| tcx.item_name(*d).as_str() == name && crate::overlay::path(tcx, *d) == format!("core::fmt::{name}"))
}

fn decode_template(t: &[u8]) -> R<Vec<Piece>> {
    let mut out = vec![]; let mut i = 0; let mut arg = 0usize;
    let u16_ = |i: usize| u16::from_le_bytes([t[i], t[i + 1]]) as usize;
    let text = |s: &[u8]| String::from_utf8(s.to_vec()).map_err(|_| "template text".to_string());
    loop {
        let n = *t.get(i).ok_or("template")?; i += 1;
        if n == 0 { break }
        if n < 0x80 { out.push(Piece::Lit(text(&t[i..i + n as usize])?)); i += n as usize; continue }
        if n == 0x80 { let l = u16_(i); i += 2; out.push(Piece::Lit(text(&t[i..i + l])?)); i += l; continue }
        let (mut flags, mut w, mut p) = (0x6000_0020u32, 0usize, 0usize);
        let mut custom = false;
        if n & 1 != 0 { flags = u32::from_le_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]]); i += 4; custom = true }
        if n & 2 != 0 { w = u16_(i); i += 2; custom = true }
        if n & 4 != 0 { p = u16_(i); i += 2; custom = true }
        if n & 8 != 0 { arg = u16_(i); i += 2 }
        let (w, p) = (if n & 16 != 0 { format!("@{w}") } else { w.to_string() }, if n & 32 != 0 { format!("@{p}") } else { p.to_string() });
        out.push(Piece::Arg { index: arg, spec: if custom { Some(format!("{flags}, {w}, {p}")) } else { None } });
        arg += 1;
    }
    // join neighbouring text
    let mut j: Vec<Piece> = vec![];
    for p in out { if let (Some(Piece::Lit(a)), Piece::Lit(c)) = (j.last_mut(), &p) { a.push_str(c); continue } j.push(p) }
    Ok(j)
}
