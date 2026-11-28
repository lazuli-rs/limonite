// Float functions that std implements with the C math library (here, JS's Math). Rounded before printing, since std
// leaves their precision unspecified.
fn r(x: f64) -> f64 { (x * 1e9).round() / 1e9 }
fn main() {
    let xs = [0.5f64, 1.0, 2.0, -0.25];
    for x in xs {
        println!("{} {} {} {} {} {} {}", r(x.tan()), r(x.sinh()), r(x.atan2(0.5)), r(x.ln_1p()), r(x.exp_m1()), r(x.powf(1.5)), r(x.cbrt()));
    }
    println!("{} {} {}", (2.0f32).powf(0.5), (1.0f32).tan(), (3.0f64).hypot(4.0));
    println!("{} {} {}", f64::INFINITY.tan().is_nan(), (-1.0f64).ln_1p(), (2.0f64).acosh().is_finite());
}
