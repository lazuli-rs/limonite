// `{:.N}` of an f64 of 1e21 or more: Rust prints the exact decimal expansion, not the shortest digits padded with zeros
// (found by fuzz/run.mjs: rt.js `$fixed` fell back to the shortest form where JS's toFixed gives exponents).
#[inline(never)] fn id(x: f64) -> f64 { x }
fn main() {
    for x in [1e21, 1e22, 1.5e300, f64::MAX, -f64::MAX, 123456789012345678901234567890.0, 2f64.powi(70), -1e21] {
        println!("{:.0} {:.3} {:.1}", x, id(x), -x);
    }
    // just below, where toFixed is still exact, and around it
    for x in [9.999999999999999e20, 1e20, 123.456, 0.5, 1.5, 2.5, -0.0] {
        println!("{:.0} {:.2} {:.5}", x, id(x), x);
    }
    // with a width (std's own formatting), and with an exponent
    println!("{:>40.2}| {:<10.1}| {:.2e} {:.0e}", 1e30, id(1e25), f64::MAX, 1e21);
}
