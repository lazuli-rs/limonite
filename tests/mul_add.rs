// mul_add: a * b + c rounded once, f64 and f32, over zeros, subnormals, extremes, infinities and NaN (rt.js `$fma`;
// found by fuzzing: f64's recursed forever through compiler-builtins' dispatch, f32's called a missing `fmaf`)
fn main() {
    let vs64 = [0.0f64, -0.0, 1.0, -1.5, 0.1, 3.0e-310, 1.0e308, -2.5e-300, 1.0 + f64::EPSILON, 123456.789, f64::MAX, f64::MIN_POSITIVE, 5e-324, f64::INFINITY, f64::NAN, 1.0 / 3.0];
    let mut h = 0u64;
    for &a in &vs64 { for &b in &vs64 { for &c in &vs64 {
        let r = a.mul_add(b, c);
        h = h.wrapping_mul(1099511628211).wrapping_add(if r.is_nan() { 1 } else { r.to_bits() });
    } } }
    println!("f64 {h:x}");
    let vs32 = [0.0f32, -0.0, 1.0, -1.5, 0.1, 1e-40, 3e38, -2.5e-30, 1.0 + f32::EPSILON, 16777217.0, f32::MAX, f32::MIN_POSITIVE, 1e-45, f32::INFINITY, f32::NAN, 1.0 / 3.0];
    let mut h = 0u64;
    for &a in &vs32 { for &b in &vs32 { for &c in &vs32 {
        let r = a.mul_add(b, c);
        h = h.wrapping_mul(1099511628211).wrapping_add(if r.is_nan() { 1 } else { r.to_bits() as u64 });
    } } }
    println!("f32 {h:x}");
    // rounded once: (1 + 2^-12)^2 is halfway between two f32s, and c just above it; through an f64 first, c is lost and
    // the tie goes to the even one below
    let (a, c) = (1.0f32 + 2f32.powi(-12), 2f32.powi(-80));
    println!("{:?} {:?} {:?}", a.mul_add(a, c), a.mul_add(a, -c), (0.1f64).mul_add(10.0, -1.0));
}
