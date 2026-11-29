//! Rewrite of once_cell 1.21.4 `tests/it/unsync_lazy.rs` `lazy_poisoning` (kind 1, docs/TEST-CORPUS.md): the first
//! deref of a Lazy whose initializer panics, panics with its message. (Upstream also derefs it a second time, after
//! catching the first panic: that state can't exist under panic=abort.)
use once_cell::unsync::Lazy;

#[test]
#[should_panic(expected = "kaboom")]
fn first_deref_panics() {
    let x: Lazy<String> = Lazy::new(|| panic!("kaboom"));
    let _ = x.len();
}
