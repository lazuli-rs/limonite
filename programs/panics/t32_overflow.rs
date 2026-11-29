// rustc-flags: -C overflow-checks=on
// T32 (docs/TORTURE.md): arithmetic overflow with overflow checks on, after operations at the edge that do not overflow (u64 through the pair lowering, i32, u8)
fn step(acc: u64, x: u64) -> u64 { acc * 3 + x }

fn main() {
    use std::hint::black_box as b;
    println!("edges {} {} {} {}", b(u64::MAX - 1) + 1, b(i32::MIN) + b(0), b(200u8) + b(55), b(-128i8) * b(1));
    println!("neg {} sub {} shl {}", -b(i64::MAX), b(5u32) - b(5), b(1u64) << b(63));
    println!("wrapping {} checked {:?} {:?}", b(u64::MAX).wrapping_mul(3), b(u64::MAX).checked_add(1), b(i32::MAX).checked_neg());
    let mut acc = 1u64;
    for i in 0..50u64 {
        acc = step(acc, i);
        if i % 8 == 0 { println!("i {} acc {}", i, acc); }
    }
    println!("finished {}", acc);
}
