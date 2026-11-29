// An f32's -0.0 displays as "-0", as an f64's (found by fuzzing: its shortest digits, "0", lost the sign)
fn main() {
    let (z, y) = (-0.0f32, -0.0f64);
    println!("{} {:?} {:.1} {:e} {:>5}| {} {:?} {:.1} {:e}", z, z, z, z, z, y, y, y, y);
    println!("{} {} {}", 0.0f32, -0.0f32 * 1.0, (-1e-40f32) * 0.0);
    println!("{:?}", [-0.0f32, 0.0, -1.5, 3.4e38]);
}
