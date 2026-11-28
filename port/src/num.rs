//! Numbers and sorting as JS does them: on the web JS's own (smaller than Rust's float formatting, float parsing and
//! sort, and exactly JS's results); natively the same results from Rust.

/// `String(n)`: JS's text of a number (`3`, `1.5`, `1e21`, `NaN`, `-Infinity`)
pub fn number_to_string(n: f64) -> String { imp::number_to_string(n) }
/// `Number(s)`: JS's number of a string (`""` and whitespace are `0`, anything unparsable `NaN`)
pub fn string_to_number(s: &str) -> f64 { imp::string_to_number(s) }

/// A stable sort by key, as `Array.prototype.sort` with a comparator: natively the standard library's; on the web a
/// small merge sort (Rust's sort is several kilobytes of JS per element type)
pub fn sort_by_key<T, K: Ord>(v: &mut [T], key: impl Fn(&T) -> K) {
    #[cfg(not(limonite))]
    v.sort_by_key(key);
    #[cfg(limonite)]
    merge_sort(v, &|a: &T, b: &T| key(a) <= key(b));
}
/// stable: equal keys keep their order (insertion sort for short runs, then merges through a buffer of indices)
#[cfg(limonite)]
fn merge_sort<T>(v: &mut [T], le: &dyn Fn(&T, &T) -> bool) {
    let n = v.len();
    if n < 2 { return }
    // sort the permutation, then apply it (no `T: Clone` needed)
    let mut idx: Vec<usize> = (0..n).collect();
    let mut buf = vec![0usize; n];
    let mut width = 1;
    while width < n {
        let mut lo = 0;
        while lo < n {
            let (mid, hi) = ((lo + width).min(n), (lo + 2 * width).min(n));
            let (mut i, mut j, mut k) = (lo, mid, lo);
            while i < mid && j < hi { if le(&v[idx[i]], &v[idx[j]]) { buf[k] = idx[i]; i += 1 } else { buf[k] = idx[j]; j += 1 } k += 1 }
            while i < mid { buf[k] = idx[i]; i += 1; k += 1 }
            while j < hi { buf[k] = idx[j]; j += 1; k += 1 }
            lo = hi;
        }
        core::mem::swap(&mut idx, &mut buf);
        width *= 2;
    }
    // apply the permutation in place by cycles: position p receives the element from idx[p]
    let mut done = vec![false; n];
    for start in 0..n {
        if done[start] || idx[start] == start { done[start] = true; continue }
        let mut p = start;
        loop {
            done[p] = true;
            let from = idx[p];
            if from == start { break }
            v.swap(p, from);
            // the element that was at `p` is now at `from`; follow where `from` must take from
            idx[p] = p;
            p = from;
            if done[p] { break }
        }
        let _ = p;
    }
}

#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use crate::js::Js;
    unsafe extern "C" {
        #[link_name = "js:= String($0)"] fn to_s(n: f64) -> String;
        #[link_name = "js:= Number($0)"] fn to_n(s: Js) -> f64;
    }
    pub fn number_to_string(n: f64) -> String { unsafe { to_s(n) } }
    pub fn string_to_number(s: &str) -> f64 { unsafe { to_n(crate::js::text(s)) } }
}
#[cfg(not(limonite))]
mod imp {
    /// JS's `Number.prototype.toString()` (ECMAScript Number::toString, radix 10): the shortest digits that round-trip,
    /// in positional notation for exponents -6..21, scientific beyond
    pub fn number_to_string(x: f64) -> String {
        if x.is_nan() { return "NaN".into() }
        if x == 0.0 { return "0".into() }
        if x.is_infinite() { return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() } }
        if x < 0.0 { return format!("-{}", number_to_string(-x)) }
        // `{:e}` is the shortest round-trip form: d.ddd e±x, so x = 0.dddd × 10^n with n = exponent + 1
        let e = format!("{x:e}");
        let (mantissa, exponent) = e.split_once('e').unwrap_or((&e, "0"));
        let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
        let k = digits.len() as i32;
        let n = exponent.parse::<i32>().unwrap_or(0) + 1;
        if k <= n && n <= 21 { return format!("{digits}{}", "0".repeat((n - k) as usize)) }
        if 0 < n && n <= 21 { return format!("{}.{}", &digits[..n as usize], &digits[n as usize..]) }
        if -6 < n && n <= 0 { return format!("0.{}{digits}", "0".repeat((-n) as usize)) }
        let (sign, e1) = if n - 1 < 0 { ('-', 1 - n) } else { ('+', n - 1) };
        if k == 1 { format!("{digits}e{sign}{e1}") } else { format!("{}.{}e{sign}{e1}", &digits[..1], &digits[1..]) }
    }
    pub fn string_to_number(s: &str) -> f64 {
        let t = s.trim();
        if t.is_empty() { return 0.0 }
        match t { "Infinity" | "+Infinity" => f64::INFINITY, "-Infinity" => f64::NEG_INFINITY, _ => if t.contains(|c: char| c.is_ascii_alphabetic() && c != 'e' && c != 'E') { f64::NAN } else { t.parse().unwrap_or(f64::NAN) } }
    }
}
