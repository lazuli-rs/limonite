//! Rewrite of indexmap 2.14.2 `tests/quick.rs` `drain_bounds` (kind 2, docs/TEST-CORPUS.md). Upstream a quickcheck
//! property that asks `Vec::drain` whether a range is valid by catching its panic, and expects `IndexMap::drain` to
//! panic too (`TestResult::must_fail`); under panic=abort it stops at its first invalid range. Split: the property over
//! the ranges that are valid for the map (its keys drained as a Vec's would be), and each kind of invalid range a
//! test of its own expecting indexmap's message (src/util.rs `simplify_range`).
use indexmap::IndexMap;
use quickcheck::{QuickCheck, TestResult};
use std::ops::Bound;

fn valid(range: (Bound<usize>, Bound<usize>), len: usize) -> bool {
    let start = match range.0 { Bound::Unbounded => 0, Bound::Included(i) if i <= len => i, Bound::Excluded(i) if i < len => i + 1, _ => return false };
    let end = match range.1 { Bound::Unbounded => len, Bound::Excluded(i) if i <= len => i, Bound::Included(i) if i < len => i + 1, _ => return false };
    start <= end
}

fn prop(insert: Vec<u8>, range: (Bound<usize>, Bound<usize>)) -> TestResult {
    let mut map = IndexMap::new();
    for &key in &insert { map.insert(key, ()); }
    if !valid(range, map.len()) { return TestResult::discard() }
    let mut keys: Vec<u8> = map.keys().copied().collect();
    keys.drain(range);
    map.drain(range);
    assert!(map.keys().eq(&keys));
    assert!(keys.iter().all(|key| map.contains_key(key)));
    TestResult::passed()
}

#[test]
fn valid_ranges() { QuickCheck::new().quickcheck(prop as fn(Vec<u8>, (Bound<usize>, Bound<usize>)) -> TestResult) }

fn map3() -> IndexMap<u8, ()> { [(1, ()), (2, ()), (3, ())].into_iter().collect() }

#[test]
#[should_panic(expected = "range start index 4 out of range for slice of length 3")]
fn start_past_len() { map3().drain(4..); }

#[test]
#[should_panic(expected = "range end index 5 out of range for slice of length 3")]
fn end_past_len() { map3().drain(..5); }

#[test]
#[should_panic(expected = "range start index Included(2) should be <= range end index Excluded(1)")]
fn start_after_end() { map3().drain((Bound::Included(2), Bound::Excluded(1))); }

#[test]
#[should_panic(expected = "range end index 3 out of range for slice of length 3")]
fn inclusive_end_at_len() { map3().drain(..=3); }
