//! Rewrite of once_cell 1.21.4 `tests/it/unsync_once_cell.rs` `get_or_try_init` (kind 2, docs/TEST-CORPUS.md), split
//! in two: an initializer that panics makes get_or_try_init panic; and, from a fresh cell, an initializer's Err leaves
//! it empty and a later Ok fills it. (Upstream also checks the cell is empty after the caught panic: that state can't
//! exist under panic=abort.)
use once_cell::unsync::OnceCell;

#[test]
#[should_panic(expected = "initializer panicked")]
fn panicking_initializer_panics() {
    let cell: OnceCell<String> = OnceCell::new();
    let _ = cell.get_or_try_init(|| -> Result<_, ()> { panic!("initializer panicked") });
}

#[test]
fn err_then_ok() {
    let cell: OnceCell<String> = OnceCell::new();
    assert!(cell.get().is_none());
    assert_eq!(cell.get_or_try_init(|| Err(())), Err(()));
    assert!(cell.get().is_none());
    assert_eq!(cell.get_or_try_init(|| Ok::<_, ()>("hello".to_string())), Ok(&"hello".to_string()));
    assert_eq!(cell.get(), Some(&"hello".to_string()));
}
