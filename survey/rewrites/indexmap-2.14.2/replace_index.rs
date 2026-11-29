//! Rewrite of indexmap 2.14.2 `tests/quick.rs` `replace_index` (kind 2, docs/TEST-CORPUS.md). Upstream a quickcheck
//! property whose out-of-bounds inputs expect a panic (`TestResult::must_fail`, which catches it), so under
//! panic=abort the whole property stops at its first such input. Split: the property over in-bounds indices, as
//! upstream checks them, and the out-of-bounds panic as a test of its own.
use indexmap::IndexMap;
use quickcheck::{QuickCheck, TestResult};

fn prop(insert: Vec<u8>, index: u8, new_key: u8) -> TestResult {
    if insert.is_empty() { return TestResult::discard() }
    let mut map = IndexMap::new();
    for &key in &insert { map.insert(key, ()); }
    let mut index = usize::from(index);
    if index >= map.len() { return TestResult::discard() }
    match map.replace_index(index, new_key) {
        Ok(old_key) => assert!(old_key == new_key || !map.contains_key(&old_key)),
        Err((i, key)) => { assert_eq!(key, new_key); index = i; }
    }
    assert_eq!(map.get_index_of(&new_key), Some(index));
    assert_eq!(map.get_index(index), Some((&new_key, &())));
    TestResult::passed()
}

#[test]
fn in_bounds() { QuickCheck::new().quickcheck(prop as fn(Vec<u8>, u8, u8) -> TestResult) }

#[test]
#[should_panic(expected = "index out of bounds: the len is 3 but the index is 3")]
fn out_of_bounds() {
    let mut map: IndexMap<u8, ()> = [(1, ()), (2, ()), (3, ())].into_iter().collect();
    let _ = map.replace_index(3, 9);
}
