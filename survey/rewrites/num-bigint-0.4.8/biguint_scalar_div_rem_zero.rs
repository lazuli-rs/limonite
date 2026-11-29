//! Rewrite of num-bigint 0.4.8 `tests/biguint_scalar.rs` `test_scalar_div_rem_zero` (kind 1, docs/TEST-CORPUS.md):
//! each of its four `catch_unwind(..).unwrap_err()` checks, a test of its own that expects the panic.
use num_bigint::BigUint;
use num_traits::{One, Zero};

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn zero_div_zero() { let _ = BigUint::zero() / 0u32; }

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn zero_rem_zero() { let _ = BigUint::zero() % 0u32; }

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn one_div_zero() { let _ = BigUint::one() / 0u32; }

#[test]
#[should_panic(expected = "attempt to divide by zero")]
fn one_rem_zero() { let _ = BigUint::one() % 0u32; }
