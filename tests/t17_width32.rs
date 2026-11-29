// T17 (docs/TORTURE.md): usize and isize wrapping at 2^32, isize::MIN, float-to-int saturation, NaN, -0.0 and f32 rounding
use std::hint::black_box as bb;

const USIZES: [usize; 9] = [0, 1, 2, 0xffff, 0x1_0000, 0x7fff_ffff, 0x8000_0000, usize::MAX - 1, usize::MAX];
const ISIZES: [isize; 9] = [0, 1, -1, 2, -2, 0x10000, isize::MAX, isize::MIN, isize::MIN + 1];

#[inline(never)]
fn usize_pair(a: usize, b: usize) {
    println!("usize {a} {b}: w {} {} {} c {:?} {:?} {:?} {:?} o {:?} {:?} {:?} s {} {} {}", a.wrapping_add(b), a.wrapping_sub(b),
        a.wrapping_mul(b), a.checked_add(b), a.checked_sub(b), a.checked_mul(b), a.checked_div(b), a.overflowing_add(b),
        a.overflowing_sub(b), a.overflowing_mul(b), a.saturating_add(b), a.saturating_sub(b), a.saturating_mul(b));
    // the high half of the 64-bit product must not leak into the usize result
    let wide = a as u64 * b as u64;
    println!("  wide {wide:#x} lo {:#x} {} cmp {:?} {} absdiff {}", wide as usize, (wide as usize) == a.wrapping_mul(b), a.cmp(&b),
        a < b, a.abs_diff(b));
}

#[inline(never)]
fn isize_pair(a: isize, b: isize) {
    println!("isize {a} {b}: w {} {} {} {} {} c {:?} {:?} {:?} {:?} {:?} o {:?} {:?} {:?} s {} {} {}", a.wrapping_add(b),
        a.wrapping_sub(b), a.wrapping_mul(b), if b == 0 { 0 } else { a.wrapping_div(b) }, if b == 0 { 0 } else { a.wrapping_rem(b) },
        a.checked_add(b), a.checked_sub(b), a.checked_mul(b), a.checked_div(b), a.checked_rem(b), a.overflowing_add(b),
        a.overflowing_mul(b), if b == 0 { (0, false) } else { a.overflowing_rem(b) }, a.saturating_add(b), a.saturating_sub(b),
        a.saturating_mul(b));
    println!("  eu {:?} {:?} cmp {:?} absdiff {} as usize {} {}", a.checked_div_euclid(b), a.checked_rem_euclid(b), a.cmp(&b),
        a.abs_diff(b), a as usize, (a as usize).wrapping_add(b as usize) as isize);
}

#[inline(never)]
fn usize_one(a: usize) {
    println!("usize {a}: neg {} {:?} lz {} tz {} ones {} swap {:#x} rev {:#x} rotl {:#x} np2 {:?} pow {:?} {} as {} {} {} {} {} {}",
        a.wrapping_neg(), a.checked_neg(), a.leading_zeros(), a.trailing_zeros(), a.count_ones(), a.swap_bytes(), a.reverse_bits(),
        a.rotate_left(9), a.checked_next_power_of_two(), a.checked_pow(2), a.wrapping_pow(3), a as isize, a as u64, a as i64,
        a as u16, a as f32, a as f64);
    for s in [0u32, 1, 16, 31, 32, 33, 63] {
        print!(" <<{s} {:#x} {:?} >>{s} {:#x} {:?}", a.wrapping_shl(s), a.checked_shl(s), a.wrapping_shr(s), a.overflowing_shr(s));
    }
    println!();
}

#[inline(never)]
fn isize_one(a: isize) {
    println!("isize {a}: neg {} {:?} {:?} {} abs {} {:?} {} {} {:?} sig {} >>31 {} >>1 {} as {} {} {} {}", a.wrapping_neg(),
        a.checked_neg(), a.overflowing_neg(), a.saturating_neg(), a.wrapping_abs(), a.checked_abs(), a.unsigned_abs(),
        a.saturating_abs(), a.overflowing_abs(), a.signum(), a >> 31, a >> 1, a as usize, a as i64, a as i128, a as i8);
}

#[inline(never)]
fn from_u64(x: u64) {
    println!("u64 {x:#x} as usize {:#x} isize {} try {:?} {:?}", x as usize, x as isize, usize::try_from(x).ok(), isize::try_from(x).ok());
}

#[inline(never)]
fn f64_to_ints(f: f64) {
    println!("f64 {f:e} ({f}): u8 {} i8 {} u16 {} i16 {} u32 {} i32 {} u64 {} i64 {} u128 {} i128 {} usize {} isize {}", f as u8,
        f as i8, f as u16, f as i16, f as u32, f as i32, f as u64, f as i64, f as u128, f as i128, f as usize, f as isize);
}
#[inline(never)]
fn f32_to_ints(f: f32) {
    println!("f32 {f:e} ({f}): u8 {} i8 {} u16 {} i16 {} u32 {} i32 {} u64 {} i64 {} u128 {} i128 {} usize {} isize {}", f as u8,
        f as i8, f as u16, f as i16, f as u32, f as i32, f as u64, f as i64, f as u128, f as i128, f as usize, f as isize);
}

#[inline(never)]
fn f32_ops(a: f32, b: f32) {
    // every result rounded to f32 (as if through Math.fround after each operation)
    let s = a + b;
    let d = a - b;
    let p = a * b;
    let q = a / b;
    let chain = (a * b + a) / (b - a) * 3.0 - 1.0;
    println!("f32 {a:?} {b:?}: + {s:?} {:#010x} - {d:?} * {p:?} {:#010x} / {q:?} {:#010x} chain {chain:?} rem {:?} sqrt {:?} as f64 {:?}",
        s.to_bits(), p.to_bits(), q.to_bits(), a % b, a.abs().sqrt(), (a * b) as f64);
}

fn main() {
    for &a in &USIZES {
        usize_one(bb(a));
        for &b in &USIZES { usize_pair(bb(a), bb(b)); }
    }
    for &a in &ISIZES {
        isize_one(bb(a));
        for &b in &ISIZES { isize_pair(bb(a), bb(b)); }
    }
    for x in [0u64, 0xffff_ffff, 0x1_0000_0000, 0x1_0000_0001, 0x1_8000_0000, 0x7fff_ffff_ffff_ffff, u64::MAX] { from_u64(bb(x)); }
    // usize arithmetic that wraps in the middle of an expression and comes back
    let mut h = bb(0usize);
    for i in 0..40usize {
        h = h.wrapping_mul(0x9e37_79b9).wrapping_add(i << (i % 32)) ^ (h >> 15);
        if i % 10 == 9 { println!("usize mix {i} {h:#x} {}", h as isize); }
    }
    let big = bb(usize::MAX);
    println!("usize index math {} {} {}", big / 2 + big / 2 + 1, (big - 3) % 7, big.div_ceil(3));
    println!("isize min {} {} {} {:?} {:?} {:?}", isize::MIN, isize::MIN as i64, bb(isize::MIN) / bb(2), bb(isize::MIN).checked_div(-1),
        bb(isize::MIN).checked_rem(-1), bb(isize::MIN).checked_rem_euclid(-1));
    println!("size {} {} bits {} {}", std::mem::size_of::<usize>(), std::mem::size_of::<isize>(), usize::BITS, isize::BITS);

    let f64s = [0.0f64, -0.0, 0.5, -0.5, 0.99999, -0.99999, 1.0, -1.0, 127.5, -128.9, 255.0, 255.9, 256.0, -129.0, 32767.9, 65535.5,
        65536.0, 2147483647.0, 2147483647.9, 2147483648.0, -2147483648.9, -2147483649.0, 4294967295.0, 4294967295.9, 4294967296.0,
        9007199254740993.0, 9.223372036854775807e18, 9.223372036854777e18, 1.8446744073709552e19, -9.223372036854775808e18,
        -9.223372036854778e18, 1.7014118346046923e38, 3.402823669209385e38, 1e300, -1e300, f64::MAX, f64::MIN, f64::MIN_POSITIVE,
        5e-324, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -f64::NAN];
    for &f in &f64s { f64_to_ints(bb(f)); }
    let f32s = [0.0f32, -0.0, 0.5, -0.5, 1.5, 255.5, 256.0, -128.5, 65535.0, 65536.0, 2147483520.0, 2147483648.0, 4294967040.0,
        4294967296.0, 9.223372e18, 9.2233725e18, 1.8446743e19, 1.8446744e19, 1.7014117e38, f32::MAX, f32::MIN, f32::MIN_POSITIVE,
        1e-45, f32::INFINITY, f32::NEG_INFINITY, f32::NAN];
    for &f in &f32s { f32_to_ints(bb(f)); }

    // NaN: comparisons, ordering, formatting; the payload of a NaN built from bits survives moves and copies
    let nan = bb(f64::NAN);
    println!("nan {} {} {} {} {:?} {:?} {} {} {}", nan == nan, nan != nan, nan < 1.0, nan > 1.0, nan.partial_cmp(&0.0), nan.max(3.0),
        nan.min(3.0), nan.is_nan(), nan.is_sign_positive());
    println!("nan bits {:#x} {:#x} {:?} {:?}", f64::NAN.to_bits(), f32::NAN.to_bits(), (-f64::NAN).is_sign_negative(), nan.total_cmp(&f64::INFINITY));
    let payload = f64::from_bits(bb(0x7ff0_0000_0000_0001));
    let qpayload = f64::from_bits(bb(0xfff8_dead_beef_0001));
    let spayload = f32::from_bits(bb(0x7f80_0001));
    let arr = [payload, qpayload];
    let copy = arr;
    println!("nan payloads {} {:#x} {:#x} {:#x} {:#x} {:#x}", payload.is_nan(), payload.to_bits(), copy[1].to_bits(), spayload.to_bits(),
        (-qpayload).to_bits(), qpayload.abs().to_bits());
    let mut sorted = vec![3.0f64, -0.0, f64::NAN, 0.0, f64::NEG_INFINITY, -f64::NAN, 1e-310, -5.0];
    sorted.sort_by(|a, b| a.total_cmp(b));
    println!("total order {:?} {:x?}", sorted, sorted.iter().map(|x| x.to_bits() >> 52).collect::<Vec<_>>());

    // -0.0
    let nz = bb(-0.0f64);
    let pz = bb(0.0f64);
    println!("-0 {} {:?} {} {:#x} {} {} {} {} {} {:?} {:?} {:?}", nz, nz, nz == pz, nz.to_bits(), nz.is_sign_negative(), 1.0 / nz,
        1.0 / pz, nz.signum(), (nz * 5.0).to_bits() >> 63, nz.total_cmp(&pz), nz.partial_cmp(&pz), -pz);
    println!("-0 ops {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}", nz + pz, nz + nz, pz - pz, nz - pz, nz * -1.0, -1.0 * pz,
        nz.copysign(1.0), 3.0f64.copysign(nz), nz.abs());
    println!("-0 round {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}", (-0.4f64).round(), (-0.5f64).round(), (-0.4f64).ceil(), (-0.9f64).trunc(),
        (-0.4f64).round_ties_even(), nz.sqrt(), nz.floor(), (-1e-300f64 * 1e-300));
    let nz32 = bb(-0.0f32);
    println!("-0 f32 {} {:?} {:#x} {:?} {:?} {:?} {}", nz32, nz32, nz32.to_bits(), nz32 as f64, (nz32 as f64).to_bits() >> 63,
        1.0 / nz32, -0.0f32 == 0.0f32);
    println!("-0 fmt {:.2} {:e} {:+} {:+?} {:08.3} {:+}", nz, nz, nz, nz, nz, pz);

    // f32 rounding
    let pairs = [(0.1f32, 0.2f32), (1.0, 3.0), (16777216.0, 1.0), (16777217.0, 1.0), (1e38, 10.0), (3.4e38, 3.4e38), (1e-30, 1e-20),
        (1.17549435e-38, 0.5), (0.7, 0.3), (-1.5, 7.25), (123456.79, 0.001), (f32::MAX, -f32::MAX), (2.0, 1e-45)];
    for &(a, b) in &pairs { f32_ops(bb(a), bb(b)); }
    let mut acc = bb(0.0f32);
    for i in 1..=1000 { acc += 1.0 / i as f32; }
    let mut acc64 = 0.0f64;
    for i in 1..=1000 { acc64 += 1.0 / i as f64; }
    println!("f32 harmonic {acc:?} {:#010x} f64 {acc64:?} {:?}", acc.to_bits(), acc64 as f32);
    let mut prod = bb(1.0f32);
    for _ in 0..30 { prod *= 1.1; }
    println!("f32 power {prod:?} {:#x}", prod.to_bits());
    for x in [0.1f64, 1.0 / 3.0, 16777217.0, 16777219.0, 0.30000001192092896, 1.0000000596046448, 1.00000005960464477539, 3.4028235677973366e38,
        3.4028236e38, 1e39, 1e-46, 1.401298464324817e-45, 7.006492321624085e-46, 1.1754942807573643e-38, -2.5, 1e-300] {
        let y = bb(x) as f32;
        println!("f64 {x:e} as f32 {y:?} {:#010x} back {:?}", y.to_bits(), y as f64);
    }
    for x in [16777217u64, 16777219, 33554435, 9007199254740993, u64::MAX, 0x8000_0080_0000_0000, 0xffff_ff7f_ffff_ffff] {
        let x = bb(x);
        println!("u64 {x} as f32 {:?} f64 {:?} i64 {:?}", x as f32, x as f64, (x as i64) as f32);
    }
    for x in [u128::MAX, 1u128 << 127, (1u128 << 104) - 1, 0xffff_ff80_0000_0000_0000_0000_0000_0000] {
        let x = bb(x);
        println!("u128 {x:#x} as f32 {:?} f64 {:?}", x as f32, x as f64);
    }
    for x in [usize::MAX, 16777217, 0x7fff_ffbf, 0x7fff_ffc0] { let x = bb(x); println!("usize {x} as f32 {:?} f64 {:?}", x as f32, x as f64); }
    for s in ["0.1", "16777217", "3.4028236e38", "1e-46", "-0", "nan", "-inf", "1.00000006"] {
        println!("parse f32 {s:?} {:?}", s.parse::<f32>().map(|f| (f, f.to_bits())));
    }
    println!("f32 consts {:?} {:?} {:?} {:?} {:#x}", f32::EPSILON, f32::MAX, f32::MIN_POSITIVE, 1.0f32 + f32::EPSILON / 2.0, (1.0f32 + f32::EPSILON).to_bits());
}
