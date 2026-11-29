// T15 (docs/TORTURE.md): u64, i64, u128 and i128 wrapping, checked, overflowing and saturating ops at every boundary; shifts of 0, 31, 32, 63 (and the 128-bit ones)
use std::hint::black_box as bb;

const U64S: [u64; 14] = [
    0, 1, 2, 0x7fff_ffff, 0x8000_0000, 0xffff_ffff, 0x1_0000_0000, 0x1_0000_0001, 0x7fff_ffff_ffff_ffff,
    0x8000_0000_0000_0000, 0x8000_0000_0000_0001, 0xffff_ffff_ffff_fffe, u64::MAX, 0xdead_beef_cafe_babe,
];
const I64S: [i64; 12] = [
    0, 1, -1, 2, -2, i32::MAX as i64, i32::MIN as i64, 0x1_0000_0000, -0x1_0000_0000, i64::MAX, i64::MIN, i64::MIN + 1,
];
const U128S: [u128; 12] = [
    0, 1, u32::MAX as u128, u64::MAX as u128, 1 << 64, (1 << 64) + 1, 1 << 96, (1 << 127) - 1, 1 << 127, u128::MAX - 1,
    u128::MAX, 0x0123_4567_89ab_cdef_fedc_ba98_7654_3210,
];
const I128S: [i128; 14] = [
    0, 1, -1, i64::MAX as i128, i64::MIN as i128, i64::MAX as i128 + 1, i64::MIN as i128 - 1, u64::MAX as i128,
    -(u64::MAX as i128), i128::MAX, i128::MIN, i128::MIN + 1, i128::MAX - 1, -0x0123_4567_89ab_cdef_fedc_ba98_7654_3210,
];
const SHIFTS: [u32; 9] = [0, 1, 31, 32, 33, 63, 64, 65, 127];

#[inline(never)]
fn u64_pair(a: u64, b: u64) {
    println!("u64 {a:#x} {b:#x}");
    println!("  wrap + {:#x} - {:#x} * {:#x}", a.wrapping_add(b), a.wrapping_sub(b), a.wrapping_mul(b));
    println!("  chk + {:x?} - {:x?} * {:x?} / {:x?} % {:x?}", a.checked_add(b), a.checked_sub(b), a.checked_mul(b), a.checked_div(b), a.checked_rem(b));
    println!("  ovf + {:x?} - {:x?} * {:x?}", a.overflowing_add(b), a.overflowing_sub(b), a.overflowing_mul(b));
    println!("  sat + {:#x} - {:#x} * {:#x}", a.saturating_add(b), a.saturating_sub(b), a.saturating_mul(b));
    println!("  cmp {} {} {} {:?} max {:#x} min {:#x}", a < b, a == b, a >= b, a.cmp(&b), a.max(b), a.min(b));
    println!("  bits & {:#x} | {:#x} ^ {:#x} absdiff {:#x}", a & b, a | b, a ^ b, a.abs_diff(b));
    let wide = a as u128 * b as u128;
    println!("  wide {:#x} hi {:#x} lo {:#x}", wide, (wide >> 64) as u64, wide as u64);
}

#[inline(never)]
fn i64_pair(a: i64, b: i64) {
    println!("i64 {a} {b}");
    println!("  wrap + {} - {} * {} / {} % {}", a.wrapping_add(b), a.wrapping_sub(b), a.wrapping_mul(b),
        if b == 0 { 0 } else { a.wrapping_div(b) }, if b == 0 { 0 } else { a.wrapping_rem(b) });
    println!("  chk + {:?} - {:?} * {:?} / {:?} % {:?} eu {:?} {:?}", a.checked_add(b), a.checked_sub(b), a.checked_mul(b),
        a.checked_div(b), a.checked_rem(b), a.checked_div_euclid(b), a.checked_rem_euclid(b));
    println!("  ovf + {:?} - {:?} * {:?} / {:?}", a.overflowing_add(b), a.overflowing_sub(b), a.overflowing_mul(b),
        if b == 0 { (0, false) } else { a.overflowing_div(b) });
    println!("  sat + {} - {} * {} / {}", a.saturating_add(b), a.saturating_sub(b), a.saturating_mul(b),
        if b == 0 { 0 } else { a.saturating_div(b) });
    println!("  cmp {} {} {:?} absdiff {} bits {:#x} {:#x}", a < b, a > b, a.cmp(&b), a.abs_diff(b), a & b, a ^ b);
    let wide = a as i128 * b as i128;
    println!("  wide {} hi {} lo {:#x}", wide, (wide >> 64) as i64, wide as u64);
}

#[inline(never)]
fn i64_one(a: i64) {
    println!("i64 {a}: neg {:?} {:?} {} {} abs {:?} {} {} {} sig {} {:?} pow {:?} {:?} {}", a.checked_neg(), a.overflowing_neg(),
        a.wrapping_neg(), a.saturating_neg(), a.checked_abs(), a.wrapping_abs(), a.saturating_abs(), a.unsigned_abs(),
        a.signum(), a.overflowing_abs(), a.checked_pow(2), a.overflowing_pow(3), a.saturating_pow(5));
    println!("  as u64 {:#x} u32 {:#x} i32 {} i16 {} u8 {} u128 {:#x} i128 {} f64 {}", a as u64, a as u32, a as i32, a as i16, a as u8,
        a as u128, a as i128, a as f64);
    println!("  lz {} tz {} ones {} lo {} swap {:#x} rev {:#x} rotl {:#x} rotr {:#x}", a.leading_zeros(), a.trailing_zeros(),
        a.count_ones(), a.leading_ones(), a.swap_bytes(), a.reverse_bits(), a.rotate_left(17), a.rotate_right(40));
}

#[inline(never)]
fn u64_one(a: u64) {
    println!("u64 {a:#x}: neg {:?} {:#x} pow {:?} {:x?} {:#x} {:#x} np2 {:?} ilog {:?} {:?} isqrt {}", a.checked_neg(), a.wrapping_neg(),
        a.checked_pow(2), a.overflowing_pow(3), a.saturating_pow(4), a.wrapping_pow(5), a.checked_next_power_of_two(),
        a.checked_ilog2(), a.checked_ilog10(), a.isqrt());
    println!("  lz {} tz {} ones {} lo {} to {} swap {:#x} rev {:#x} rotl31 {:#x} rotl32 {:#x} rotr33 {:#x} be {:x?}", a.leading_zeros(),
        a.trailing_zeros(), a.count_ones(), a.leading_ones(), a.trailing_ones(), a.swap_bytes(), a.reverse_bits(),
        a.rotate_left(31), a.rotate_left(32), a.rotate_right(33), a.to_be_bytes());
    println!("  as i64 {} u32 {:#x} i32 {} u16 {} i8 {} f64 {} f32 {} u128 {:#x} i128 {}", a as i64, a as u32, a as i32, a as u16,
        a as i8, a as f64, a as f32, a as u128, a as u64 as i64 as i128);
}

#[inline(never)]
fn shifts64(a: u64, b: i64, s: u32) {
    // a plain shift by >= 64 is an overflow; wrapping_* masks, checked_* gives None, overflowing_* says so
    let (p, q) = if s < 64 { (format!("{:#x}", a << s), format!("{:#x}", a >> s)) } else { ("-".into(), "-".into()) };
    let (r, t) = if s < 64 { (format!("{}", b << s), format!("{}", b >> s)) } else { ("-".into(), "-".into()) };
    println!("sh {s:>3} u64 {a:#x}: << {p} >> {q} w {:#x} {:#x} c {:x?} {:x?} o {:x?} {:x?} rot {:#x} {:#x}", a.wrapping_shl(s),
        a.wrapping_shr(s), a.checked_shl(s), a.checked_shr(s), a.overflowing_shl(s), a.overflowing_shr(s), a.rotate_left(s),
        a.rotate_right(s));
    println!("  i64 {b}: << {r} >> {t} w {} {} c {:?} {:?} o {:?}", b.wrapping_shl(s), b.wrapping_shr(s), b.checked_shl(s),
        b.checked_shr(s), b.overflowing_shr(s));
}

#[inline(never)]
fn u128_pair(a: u128, b: u128) {
    println!("u128 {a:#x} {b:#x}");
    println!("  wrap + {:#x} - {:#x} * {:#x}", a.wrapping_add(b), a.wrapping_sub(b), a.wrapping_mul(b));
    println!("  chk + {:x?} - {:x?} * {:x?} / {:x?} % {:x?}", a.checked_add(b), a.checked_sub(b), a.checked_mul(b), a.checked_div(b),
        a.checked_rem(b));
    println!("  ovf + {:x?} - {:x?} * {:x?}", a.overflowing_add(b), a.overflowing_sub(b), a.overflowing_mul(b));
    println!("  sat + {:#x} - {:#x} * {:#x} cmp {:?} {} absdiff {:#x}", a.saturating_add(b), a.saturating_sub(b), a.saturating_mul(b),
        a.cmp(&b), a < b, a.abs_diff(b));
}

#[inline(never)]
fn i128_pair(a: i128, b: i128) {
    println!("i128 {a} {b}");
    println!("  wrap + {} - {} * {} / {} % {}", a.wrapping_add(b), a.wrapping_sub(b), a.wrapping_mul(b),
        if b == 0 { 0 } else { a.wrapping_div(b) }, if b == 0 { 0 } else { a.wrapping_rem(b) });
    println!("  chk + {:?} - {:?} * {:?} / {:?} % {:?}", a.checked_add(b), a.checked_sub(b), a.checked_mul(b), a.checked_div(b),
        a.checked_rem(b));
    println!("  ovf + {:?} - {:?} * {:?}", a.overflowing_add(b), a.overflowing_sub(b), a.overflowing_mul(b));
    println!("  sat + {} - {} * {} cmp {:?} {} {} absdiff {}", a.saturating_add(b), a.saturating_sub(b), a.saturating_mul(b),
        a.cmp(&b), a < b, a >= b, a.abs_diff(b));
}

#[inline(never)]
fn i128_one(a: i128) {
    println!("i128 {a}: neg {:?} {} {} abs {:?} {} {} sig {} lz {} tz {} ones {} swap {:#x} rotl {:#x}", a.checked_neg(),
        a.wrapping_neg(), a.saturating_neg(), a.checked_abs(), a.wrapping_abs(), a.unsigned_abs(), a.signum(), a.leading_zeros(),
        a.trailing_zeros(), a.count_ones(), a.swap_bytes(), a.rotate_left(65));
    println!("  as u128 {:#x} i64 {} u64 {:#x} i32 {} u8 {} f64 {} f32 {}", a as u128, a as i64, a as u64, a as i32, a as u8, a as f64,
        a as f32);
}

#[inline(never)]
fn shifts128(a: u128, b: i128, s: u32) {
    println!("sh {s:>3} u128 {a:#x}: << {:#x} >> {:#x} c {:x?} {:x?} w {:#x} rot {:#x}", a << s, a >> s, a.checked_shl(s + 1),
        a.checked_shr(s + 1), a.wrapping_shl(s + 1), a.rotate_right(s));
    println!("  i128 {b}: << {} >> {} w {} o {:?}", b << s, b >> s, b.wrapping_shr(s + 1), b.overflowing_shl(s + 1));
}

fn main() {
    for &a in &U64S {
        u64_one(bb(a));
        for &b in &U64S { u64_pair(bb(a), bb(b)); }
    }
    for &a in &I64S {
        i64_one(bb(a));
        for &b in &I64S { i64_pair(bb(a), bb(b)); }
    }
    for &s in &SHIFTS {
        for (&a, &b) in U64S.iter().zip(I64S.iter()).step_by(2) { shifts64(bb(a), bb(b), bb(s)); }
    }
    for &a in &U128S {
        for &b in &U128S { u128_pair(bb(a), bb(b)); }
    }
    for &a in &I128S {
        i128_one(bb(a));
        for &b in &I128S { i128_pair(bb(a), bb(b)); }
    }
    for s in [0u32, 1, 31, 32, 63, 64, 65, 95, 96, 126] {
        for (&a, &b) in U128S.iter().zip(I128S.iter()).step_by(3) { shifts128(bb(a), bb(b), bb(s)); }
    }
    // carries between the 32-bit halves: a chain of adds and subs that crosses every half boundary
    let mut acc = bb(0u64);
    let mut sacc = bb(0i64);
    let mut wacc = bb(0u128);
    for i in 0..64u32 {
        let step = bb(0xffff_ffffu64).wrapping_shl(i).wrapping_add(i as u64);
        acc = acc.wrapping_add(step).rotate_left(7) ^ (acc >> 3);
        sacc = sacc.wrapping_sub(step as i64).wrapping_mul(-3);
        wacc = wacc.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(step as u128) ^ (wacc >> 61);
        if i % 8 == 7 { println!("chain {i}: {acc:#018x} {sacc} {wacc:#x}"); }
    }
    // the parse/print round trip of every boundary
    for &a in &U64S { let s = a.to_string(); println!("parse u64 {s} {:?} {:?}", s.parse::<u64>(), s.parse::<i64>()); }
    for &a in &I128S { let s = a.to_string(); println!("parse i128 {s} {:?} {:?}", s.parse::<i128>().map(|v| v == a), s.parse::<u128>().ok()); }
    println!("{:?} {:?}", "18446744073709551616".parse::<u64>(), "-9223372036854775809".parse::<i64>());
}
