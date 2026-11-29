//! Rewrite of indexmap 2.14.2 `tests/quick.rs` `vacant_replace_index` (kind 2, docs/TEST-CORPUS.md). Upstream a
//! quickcheck property whose out-of-bounds inputs expect a panic (`TestResult::must_fail`, from `IndexMap::replace_index`
//! there), so under panic=abort the property stops at its first such input. Split: the property over in-bounds
//! indices, as upstream checks them, and the out-of-bounds panic of `VacantEntry::replace_index` itself (which
//! upstream's must_fail branch doesn't reach).
use indexmap::map::Entry;
use indexmap::IndexMap;
use quickcheck::{QuickCheck, TestResult};

fn prop(insert: Vec<u8>, index: u8, new_key: u8) -> TestResult {
    if insert.is_empty() { return TestResult::discard() }
    let mut map = IndexMap::new();
    for &key in &insert { map.insert(key, ()); }
    let index = usize::from(index);
    let Some((&old_key, &())) = map.get_index(index) else { return TestResult::discard() };
    match map.entry(new_key) {
        Entry::Occupied(_) => return TestResult::discard(),
        Entry::Vacant(entry) => {
            let (replaced_key, entry) = entry.replace_index(index);
            assert_eq!(old_key, replaced_key);
            assert_eq!(*entry.key(), new_key);
        }
    };
    assert!(!map.contains_key(&old_key));
    assert_eq!(map.get_index_of(&new_key), Some(index));
    assert_eq!(map.get_index(index), Some((&new_key, &())));
    TestResult::passed()
}

#[test]
fn in_bounds() { QuickCheck::new().quickcheck(prop as fn(Vec<u8>, u8, u8) -> TestResult) }

#[test]
#[should_panic(expected = "index out of bounds: the len is 2 but the index is 5")]
fn vacant_out_of_bounds() {
    let mut map: IndexMap<u8, ()> = [(1, ()), (2, ())].into_iter().collect();
    match map.entry(9) { Entry::Vacant(e) => { let _ = e.replace_index(5); } Entry::Occupied(_) => unreachable!() }
}
