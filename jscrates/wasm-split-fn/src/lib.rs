//! Three `#[wasm]` functions (and a few more for the other boundary types). On the web each runs in
//! `wasm_split_fn.wasm`, the rest of the crate (main, the tests) in JS; natively all of it is ordinary Rust.
use limonite_wasm::wasm;

/// Adler-32 of the bytes
#[wasm]
pub fn checksum(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &x in chunk { a += x as u32; b += a; }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// Words separated by Unicode white space
#[wasm]
pub fn word_count(text: &str) -> u32 {
    text.split_whitespace().count() as u32
}

/// How many values fall in each of `buckets` equal parts of [min, max]; panics on a value that is not finite
#[wasm]
pub fn histogram(values: &[f64], buckets: u32) -> Vec<u32> {
    assert!(buckets > 0, "histogram: buckets must be at least 1");
    let mut out = vec![0u32; buckets as usize];
    if values.is_empty() { return out }
    for v in values { assert!(v.is_finite(), "histogram: values must be finite, got {v}"); }
    let (lo, hi) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let width = (hi - lo) / buckets as f64;
    for &v in values {
        let i = if width == 0.0 { 0 } else { (((v - lo) / width) as usize).min(buckets as usize - 1) };
        out[i] += 1;
    }
    out
}

/// Scales the values in place so that the largest magnitude is 1 (`&mut` slices are copied back)
#[wasm]
pub fn normalize(values: &mut [f32]) {
    let m = values.iter().fold(0f32, |m, v| m.max(v.abs()));
    if m > 0.0 { for v in values.iter_mut() { *v /= m } }
}

/// An owned String in, a new one out
#[wasm]
pub fn shout(text: String) -> String {
    let mut s = text.to_uppercase();
    s.push('!');
    s
}

/// 64-bit integers (BigInt in JS), bool and small integers
#[wasm]
pub fn mix(a: i64, b: u64, negate: bool, shift: i8) -> u64 {
    let x = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b;
    let x = x.rotate_left(shift as u32 & 63);
    if negate { !x } else { x }
}

/// An owned Vec in and out
#[wasm]
pub fn run_lengths(bytes: Vec<u8>) -> Vec<u16> {
    let mut out = vec![];
    let mut i = 0;
    while i < bytes.len() {
        let mut j = i;
        while j < bytes.len() && bytes[j] == bytes[i] { j += 1 }
        out.push((j - i) as u16);
        i = j;
    }
    out
}

// Every type that crosses, at its extremes, there and back (docs/TORTURE.md T36): the values must come back as natively
#[wasm] pub fn ints8(a: u8, b: i8) -> u32 { (a as u32) << 8 | b as u8 as u32 }
#[wasm] pub fn ints16(a: u16, b: i16) -> i32 { a as i32 - b as i32 }
#[wasm] pub fn ints32(a: u32, b: i32) -> u32 { a ^ b as u32 }
#[wasm] pub fn ints64(a: u64, b: i64) -> i64 { (a as i64).wrapping_add(b) }
#[wasm] pub fn echo_u64(a: u64) -> u64 { a }
#[wasm] pub fn echo_i64(a: i64) -> i64 { a }
#[wasm] pub fn echo_usize(a: usize) -> usize { a }
#[wasm] pub fn echo_f32(x: f32) -> f32 { x }
#[wasm] pub fn echo_f64(x: f64) -> f64 { x }
#[wasm] pub fn not(b: bool) -> bool { !b }
/// what the wasm side sees of a str: its length and chars
#[wasm] pub fn seen(s: &str) -> String { format!("{} {:?}", s.len(), s) }
#[wasm] pub fn echo_string(s: String) -> String { s }
#[wasm] pub fn lens(a: &[u8], b: &[i16], c: &[u32], d: &[f64]) -> u32 { (a.len() + b.len() * 10 + c.len() * 100 + d.len() * 1000) as u32 }
#[wasm] pub fn negate_all(v: &mut [i32]) { for x in v.iter_mut() { *x = x.wrapping_neg() } }
#[wasm] pub fn f64_bits(v: Vec<f64>) -> Vec<u32> { v.iter().flat_map(|x| { let b = x.to_bits(); [(b >> 32) as u32, b as u32] }).collect() }
#[wasm] pub fn rev_f32(v: Vec<f32>) -> Vec<f32> { v.into_iter().rev().collect() }
#[wasm] pub fn rev_i8(v: Vec<i8>) -> Vec<i8> { v.into_iter().rev().collect() }
