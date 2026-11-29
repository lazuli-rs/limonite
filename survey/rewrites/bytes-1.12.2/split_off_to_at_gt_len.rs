//! Rewrite of bytes 1.12.2 `tests/test_bytes.rs` `split_off_to_at_gt_len` (kind 2, docs/TEST-CORPUS.md; upstream is
//! `#[cfg_attr(not(panic = "unwind"), ignore)]`), split in three: splitting a frozen BytesMut at its length is fine,
//! and one past it panics, for split_to and for split_off.
use bytes::{BufMut, Bytes, BytesMut};

fn make_bytes() -> Bytes {
    let mut bytes = BytesMut::with_capacity(100);
    bytes.put_slice(&[10, 20, 30, 40]);
    bytes.freeze()
}

#[test]
fn at_len() {
    assert!(make_bytes().split_to(4).len() == 4);
    assert!(make_bytes().split_off(4).is_empty());
}

#[test]
#[should_panic(expected = "split_to out of bounds")]
fn split_to_past_len() { let _ = make_bytes().split_to(5); }

#[test]
#[should_panic(expected = "split_off out of bounds")]
fn split_off_past_len() { let _ = make_bytes().split_off(5); }
