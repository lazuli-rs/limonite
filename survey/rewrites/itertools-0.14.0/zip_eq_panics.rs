//! Rewrite of itertools 0.14.0 `tests/quick.rs` `zip_eq_panics` (kind 1, docs/TEST-CORPUS.md). Upstream it is a
//! quickcheck property over two vectors of different lengths, with a panic quickcheck catches; here the lengths differ
//! by construction, and the panic is expected.
use itertools::free::zip_eq;

#[test]
#[should_panic(expected = "itertools: .zip_eq() reached end of one iterator before the other")]
fn first_shorter() { zip_eq([1u8, 2].iter(), [1u8, 2, 3].iter()).for_each(|_| {}) }

#[test]
#[should_panic(expected = "itertools: .zip_eq() reached end of one iterator before the other")]
fn second_shorter() { zip_eq([1u8, 2, 3].iter(), [1u8].iter()).for_each(|_| {}) }

#[test]
#[should_panic(expected = "itertools: .zip_eq() reached end of one iterator before the other")]
fn one_empty() { zip_eq(Vec::<u8>::new().iter(), [7u8].iter()).for_each(|_| {}) }
