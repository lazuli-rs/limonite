use std::hint::black_box as bb;
fn main() {
    for a in [0i32, 1, -1, 7, i32::MAX, i32::MIN, 12345] { for b in [1i32, -1, 3, i32::MAX, i32::MIN] {
        let (a, b) = (bb(a), bb(b));
        println!("{} {} {} {} {}", a.wrapping_add(b), a.wrapping_sub(b), a.wrapping_mul(b), a.wrapping_div(b), a.wrapping_rem(b));
        println!("{:?} {:?} {:?} {:?}", a.checked_add(b), a.checked_mul(b), a.overflowing_sub(b), a.saturating_add(b));
        println!("{} {} {} {}", a & b, a | b, a ^ b, !a);
    } }
    for a in [0u32, 1, u32::MAX, 0x8000_0000, 77] { let a = bb(a);
        println!("{} {} {} {} {}", a.leading_zeros(), a.trailing_zeros(), a.count_ones(), a.rotate_left(5), a.swap_bytes());
        println!("{} {} {}", a.wrapping_mul(0x9E37_79B9), a.wrapping_add(u32::MAX), a.pow(1));
        println!("{} {} {} {}", a as u8, a as i8, a as i16, a as u16);
    }
    for s in [0u32, 1, 31, 7] { let s = bb(s); println!("{} {} {} {}", bb(-100i32) >> s, bb(100i32) << s, bb(0xF000_0000u32) >> s, bb(3u8).wrapping_shl(s)); }
    for a in [0u64, 1, u64::MAX, 1 << 63, 0x1234_5678_9ABC_DEF0] { for b in [1u64, 3, u64::MAX] { let (a, b) = (bb(a), bb(b));
        println!("{} {} {} {} {}", a.wrapping_add(b), a.wrapping_sub(b), a.wrapping_mul(b), a / b, a % b);
        println!("{} {} {} {:?}", a.rotate_left(13), a.leading_zeros(), a.trailing_zeros(), a.checked_mul(b));
        println!("{} {} {}", a as u32, a as i64, a as f64);
    } }
    for a in [i64::MIN, -1, 0, i64::MAX] { let a = bb(a); println!("{} {} {} {}", a.wrapping_neg(), a >> 3, a as i32, a.wrapping_abs()); }
    for x in [0u128, u128::MAX, 1 << 100] { let x = bb(x); println!("{} {} {}", x.wrapping_mul(3), x >> 64, x as u64); }
    for f in [0.0f64, -1.5, 1e10, -1e10, f64::NAN, f64::INFINITY, 255.9, 3e20] { let f = bb(f); println!("{} {} {} {} {}", f as i32, f as u8, f as u32, f as i64, f as u64); }
    for f in [0.1f32, 1.0 / 3.0, 16777217.0, 1e-7] { let f = bb(f); println!("{} {} {}", f, f as f64, f * 3.0); }
    for f in [0.5f64, 1.5, 2.5, -0.5, 1e21, 1.0e-7, 123456.789] { let f = bb(f); println!("{} {:.0} {:.1} {:.3} {} {} {}", f, f, f, f, f.round(), f.floor(), f.sqrt()); }
    println!("{:?} {:?} {:?}", bb(1.0f64), bb(1e16f64), bb(0.1f32));
    println!("{:5}|{:<5}|{:^5}|{:>5}|{:05}|{:+}|{:x}|{:#x}|{:#b}|{:08.3}", 42, 42, 42, 42, 42, 42, 255, 255, 5, 3.14159);
    println!("{:>6}|{:<6}|{:^6}|{:*^7}|{:.2}", "ab", "ab", "ab", "ab", "abcdef");
    println!("{:?} {:?} {:?} {:?}", "a\"b\n\u{e9}", 'x', '\'', "tab\t");
    let a = bb(200u8); println!("{} {:?} {:?} {}", a.wrapping_add(100), a.checked_add(100), a.overflowing_add(100), a.saturating_add(100));
    let c = bb('a'); println!("{} {} {:?} {:?}", c as u32, (c as u8 + 1) as char, char::from_u32(0xD800), char::from_digit(7, 10));
    println!("{}", usize::MAX); println!("{}", bb(0usize).wrapping_sub(1));
}
