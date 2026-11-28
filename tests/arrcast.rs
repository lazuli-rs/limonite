// Arrays compared with slices and taken out of slices, for element types kept in plain JS arrays (bool, u128, i64
// pairs, Option) as well as typed arrays. `[T; N] == [T]` goes through a cast of the slice's pointer to `&[T; N]`.
fn check<T: PartialEq + Copy + std::fmt::Debug>(buf: [T; 3], s: &[T]) {
    println!("{} {} {:?}", &buf == s, buf == s[1..4], <&[T; 3]>::try_from(&s[1..4]).map(|a| *a));
}
fn main() {
    check([true, false, true], &[true, false, true, false, true]);
    check([1u128 << 100, 2, 3], &[1u128 << 100, 2, 3, 4]);
    check([u64::MAX, 0, 7], &[u64::MAX, 0, 7, 9]);
    check([Some(1u8), None, Some(3)], &[Some(1), None, Some(3), None]);
    check(['a', 'b', 'c'], &['x', 'a', 'b', 'c']);
    check([1.5f64, -0.0, 2.0], &[1.5, -0.0, 2.0, 3.0]);
    let v: Vec<bool> = vec![false, true, true, false];
    let w: [bool; 2] = v[1..3].try_into().unwrap();
    println!("{w:?} {}", v.windows(2).filter(|p| *p == [true, true]).count());
    let bits: [bool; 4] = unsafe { std::mem::transmute(0x01000101u32) };
    let back: u16 = unsafe { std::mem::transmute([true, false]) };
    println!("{bits:?} {back}");
}
