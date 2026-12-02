//! Names for std functions that the backend replaces. They are never inlined by rustc, so calls to them stay visible.
use rustc_hir::def::DefKind;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::{self, TyCtxt};
use rustc_middle::ty::print::{with_no_trimmed_paths, with_no_visible_paths};

pub fn path(tcx: TyCtxt<'_>, def: DefId) -> String {
    let s = with_no_visible_paths!(with_no_trimmed_paths!(tcx.def_path_str(def)));
    if def.is_local() { format!("{}::{}", tcx.crate_name(def.krate), s) } else { s }
}

/// `alloc::raw_vec::RawVec::grow_one`, `<core::slice::iter::Iter as Iterator>::next`, `core::panicking::panic`.
pub fn key(tcx: TyCtxt<'_>, def: DefId) -> Option<String> {
    let kr = tcx.crate_name(def.krate);
    if !matches!(kr.as_str(), "core" | "alloc" | "std" | "hashbrown" | "test" | "getrandom") { return None; }
    let name = tcx.opt_item_name(def)?;
    match tcx.def_kind(def) {
        DefKind::Fn => Some(path(tcx, def)),
        DefKind::AssocFn => {
            let parent = tcx.parent(def);
            match tcx.def_kind(parent) {
                DefKind::Trait => Some(format!("{}::{}", path(tcx, parent), name)),
                DefKind::Impl { of_trait } => {
                    let st = tcx.type_of(parent).instantiate_identity().skip_norm_wip();
                    let s = match st.kind() {
                        ty::Adt(a, _) => path(tcx, a.did()),
                        ty::Str => "str".into(),
                        ty::Slice(_) => "[]".into(),
                        ty::RawPtr(..) => "ptr".into(),
                        ty::Ref(..) => "ref".into(),
                        ty::Param(_) => "T".into(),
                        _ => with_no_trimmed_paths!(format!("{st}")),
                    };
                    if of_trait {
                        let t = tcx.impl_trait_ref(parent).instantiate_identity().skip_norm_wip();
                        Some(format!("<{} as {}>::{}", s, tcx.item_name(t.def_id), name))
                    } else {
                        Some(format!("{s}::{name}"))
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

const KEYS: &[&str] = &[
    // storage of Vec, String, Box<[T]>
    "alloc::raw_vec::RawVec::new_in", "alloc::raw_vec::RawVec::with_capacity", "alloc::raw_vec::RawVec::with_capacity_in",
    "alloc::raw_vec::RawVec::with_capacity_zeroed", "alloc::raw_vec::RawVec::with_capacity_zeroed_in", "alloc::raw_vec::RawVec::try_with_capacity_in",
    "alloc::raw_vec::RawVec::into_box", "alloc::raw_vec::RawVec::from_raw_parts_in", "alloc::raw_vec::RawVec::from_nonnull_in",
    "alloc::raw_vec::RawVec::ptr", "alloc::raw_vec::RawVec::non_null", "alloc::raw_vec::RawVec::capacity", "alloc::raw_vec::RawVec::allocator",
    "alloc::raw_vec::RawVec::grow_one", "alloc::raw_vec::RawVec::reserve", "alloc::raw_vec::RawVec::reserve_exact",
    "alloc::raw_vec::RawVec::try_reserve", "alloc::raw_vec::RawVec::try_reserve_exact", "alloc::raw_vec::RawVecInner::try_reserve", "alloc::raw_vec::RawVecInner::try_reserve_exact", "alloc::raw_vec::RawVec::shrink_to_fit",
    "alloc::raw_vec::RawVec::try_shrink_to_fit", "<alloc::raw_vec::RawVec as Drop>::drop",
    // common Vec and slice operations, for readable output
    "alloc::vec::Vec::push", "alloc::vec::Vec::pop", "alloc::vec::Vec::clear", "alloc::vec::Vec::as_ptr", "alloc::vec::Vec::as_mut_ptr",
    "alloc::vec::Vec::as_slice", "alloc::vec::Vec::as_mut_slice", "<alloc::vec::Vec as Deref>::deref", "<alloc::vec::Vec as DerefMut>::deref_mut",
    "<alloc::vec::Vec as Index>::index", "<alloc::vec::Vec as IndexMut>::index_mut", "alloc::vec::Vec::swap_remove",
    "<alloc::vec::Vec as SpecFromIter>::from_iter", "alloc::slice::box_assume_init_into_vec_unsafe",
    "core::slice::iter::Iter::new", "core::slice::iter::IterMut::new",
    "<core::slice::iter::Iter as Iterator>::next", "<core::slice::iter::IterMut as Iterator>::next",
    "<core::slice::iter::Iter as DoubleEndedIterator>::next_back", "<core::slice::iter::IterMut as DoubleEndedIterator>::next_back",
    "<core::slice::iter::Iter as ExactSizeIterator>::len", "<core::slice::iter::Iter as Iterator>::size_hint",
    "[]::swap", "core::slice::sort::shared::pivot::choose_pivot", "<core::ops::range::RangeInclusive as Iterator>::next", "[]::get", "[]::get_mut",
    // moving out of vectors and arrays
    "<alloc::vec::Vec as IntoIterator>::into_iter", "<[T; N] as IntoIterator>::into_iter",
    "<alloc::vec::into_iter::IntoIter as Iterator>::next", "<alloc::vec::into_iter::IntoIter as DoubleEndedIterator>::next_back", "<alloc::vec::into_iter::IntoIter as Iterator>::size_hint",
    "<alloc::vec::into_iter::IntoIter as Drop>::drop", "<core::array::iter::IntoIter as Drop>::drop", "alloc::vec::into_iter::IntoIter::as_slice",
    "<core::array::iter::IntoIter as Iterator>::next", "<core::array::iter::IntoIter as DoubleEndedIterator>::next_back", "<core::array::iter::IntoIter as Iterator>::size_hint",
    "core::array::iter::IntoIter::new_unchecked", "<core::array::iter::IntoIter as Clone>::clone", "core::array::iter::IntoIter::as_slice", "<core::array::iter::IntoIter as ExactSizeIterator>::len", "[]::rotate_left", "[]::rotate_right",
    "alloc::vec::into_iter::IntoIter::forget_allocation_drop_remaining", "alloc::vec::into_iter::IntoIter::forget_remaining_elements",
    // copying text
    "<alloc::string::String as From>::from", "<str as ToOwned>::to_owned", "<str as SpecToString>::spec_to_string", "<alloc::string::String as Clone>::clone", "[]::to_vec",
    "alloc::string::String::new", "alloc::string::String::with_capacity", "alloc::string::String::reserve", "alloc::string::String::push_str", "str::to_lowercase", "str::to_uppercase", "alloc::string::String::push",
    // Rc<[T]>, Arc<str>: the header and the elements as one object
    "alloc::rcs::rc::Rc::allocate_for_slice", "alloc::rcs::arc::Arc::allocate_for_slice", "alloc::rcs::rc::Rc::allocate_for_slice_in", "alloc::rcs::arc::Arc::allocate_for_slice_in",
    "test::test_main_env_args_abort", "test::test_main_env_args", "test::test_main_static", "test::test_main_static_abort",
    // getrandom 0.1 and 0.2 have no custom backend that can be chosen from outside; 0.3 and later use the custom one
    "getrandom::getrandom",
    "std::sys::time::unsupported::Instant::now", "std::sys::time::unsupported::limonite_system_now",
    // a real blocking sleep where the host allows one (Atomics.wait); a clear panic where it does not
    "std::sys::thread::unsupported::sleep",
    "core::ptr::swap_nonoverlapping",
    "std::sys::env::unsupported::limonite_env_all", "std::sys::env::unsupported::limonite_env_get", "std::sys::env::unsupported::limonite_env_set",
    "std::panicking::begin_panic", "std::panic::panic_any",
    // std's stdout and stderr on this target accept bytes and drop them; these send them to the console
    "<std::sys::stdio::unsupported::Stdout as Write>::write", "<std::sys::stdio::unsupported::Stderr as Write>::write",
    // whether an Rc's counts are kept (patch-std.py, rcfree.rs)
    "alloc::rcs::rc::limonite_counted",
    "alloc::rcs::rc::Rc::new_uninit", "alloc::rcs::arc::Arc::new_uninit", "alloc::rc::Rc::new_uninit", "alloc::sync::Arc::new_uninit",
    "alloc::rcs::rc::Rc::new_uninit_in", "alloc::rcs::arc::Arc::new_uninit_in", "alloc::rc::Rc::new_uninit_in", "alloc::sync::Arc::new_uninit_in",
    "alloc::rcs::rc::Rc::as_ptr", "alloc::rcs::arc::Arc::as_ptr", "alloc::rc::Rc::as_ptr", "alloc::sync::Arc::as_ptr",
    "alloc::rcs::rc::Rc::from_raw_in", "alloc::rcs::arc::Arc::from_raw_in", "alloc::rc::Rc::from_raw_in", "alloc::sync::Arc::from_raw_in",
    // (a Weak of a trait object only: the others compile std's body)
    "alloc::rcs::rc::Weak::as_ptr", "alloc::rcs::arc::Weak::as_ptr", "alloc::rc::Weak::as_ptr", "alloc::sync::Weak::as_ptr",
    "alloc::rcs::rc::Weak::from_raw_in", "alloc::rcs::arc::Weak::from_raw_in", "alloc::rc::Weak::from_raw_in", "alloc::sync::Weak::from_raw_in",
    "alloc::rcs::rc::Rc::from_box_in", "alloc::rcs::arc::Arc::from_box_in", "alloc::rc::Rc::from_box_in", "alloc::sync::Arc::from_box_in",
    "alloc::rcs::rc::Rc::allocate_for_ptr_in", "alloc::rcs::arc::Arc::allocate_for_ptr_in", "alloc::rcs::rc::Rc::allocate_for_ptr", "alloc::rcs::arc::Arc::allocate_for_ptr", "alloc::rc::Rc::allocate_for_slice", "alloc::sync::Arc::allocate_for_slice", "alloc::rc::Rc::allocate_for_slice_in", "alloc::sync::Arc::allocate_for_slice_in",
    // boxes
    "alloc::boxed::Box::new", "alloc::boxed::box_new", "alloc::boxed::Box::new_uninit", "alloc::boxed::Box::new_uninit_in", "alloc::boxed::Box::new_in", "alloc::alloc::exchange_malloc",
    // formatting and output
    "core::fmt::rt::Argument::new", "core::fmt::rt::Argument::new_display", "core::fmt::rt::Argument::new_debug", "core::fmt::rt::Argument::new_lower_hex",
    "core::fmt::rt::Argument::new_upper_hex", "core::fmt::rt::Argument::new_binary", "core::fmt::rt::Argument::new_octal", "core::fmt::rt::Argument::new_lower_exp", "core::fmt::rt::Argument::new_upper_exp", "core::fmt::rt::Argument::new_pointer", "core::fmt::rt::Argument::new_debug_noop", "core::fmt::rt::Argument::from_usize", "core::fmt::rt::Argument::as_u16",
    "core::fmt::Arguments::new", "core::fmt::Arguments::from_str", "core::fmt::Arguments::from_str_nonconst", "core::fmt::Arguments::as_str", "core::fmt::Arguments::as_statically_known_str",
    "core::fmt::Arguments::estimated_capacity", "core::fmt::rt::Argument::fmt", "std::io::stdio::_print", "std::io::stdio::_eprint", "std::io::stdio::attempt_print_to_stderr",
    "alloc::fmt::format", "core::fmt::write", "alloc::fmt::format::format_inner",
    // strings
    "core::str::converts::from_utf8", "core::str::validations::run_utf8_validation",
    "<str as PartialEq>::eq", "<alloc::string::String as PartialEq>::eq",
    "str::contains", "str::starts_with", "str::ends_with", "str::replace", "str::replacen",
    // panics
    "core::panicking::panic", "core::panicking::panic_fmt", "core::panicking::panic_nounwind", "core::panicking::panic_nounwind_fmt",
    "core::panicking::panic_display", "core::panicking::panic_str_2015", "core::panicking::panic_explicit",
    "core::panicking::panic_bounds_check", "core::panicking::panic_misaligned_pointer_dereference", "core::panicking::panic_cannot_unwind",
    "core::panicking::assert_failed", "core::panicking::assert_failed_inner",
    "core::option::unwrap_failed", "core::option::expect_failed", "core::result::unwrap_failed",
    "std::sys::random::hashmap_random_keys", "std::process::exit", "std::process::abort", "std::alloc::handle_alloc_error", "alloc::alloc::handle_alloc_error",
    "alloc::raw_vec::handle_error", "alloc::raw_vec::capacity_overflow",
    // allocation that only unsafe code sees
    "alloc::alloc::alloc", "alloc::alloc::dealloc", "alloc::alloc::realloc", "alloc::alloc::alloc_zeroed",
    "alloc::alloc::realloc_nonnull", "alloc::alloc::dealloc_nonnull",
    "std::sys::alloc::wasm::alloc", "std::sys::alloc::wasm::alloc_zeroed", "std::sys::alloc::wasm::dealloc", "std::sys::alloc::wasm::realloc",
    "<alloc::alloc::Global as Allocator>::allocate", "<alloc::alloc::Global as Allocator>::deallocate",
    "<alloc::alloc::Global as Allocator>::allocate_zeroed",
];

pub fn is_overlay(tcx: TyCtxt<'_>, def: DefId) -> Option<&'static str> {
    let name = tcx.opt_item_name(def)?;
    // cheap filter before building the key
    if !KEYS.iter().any(|k| k.ends_with(name.as_str())) { return None; }
    let k = key(tcx, def)?;
    KEYS.iter().copied().find(|x| **x == *k)
}
