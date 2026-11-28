// arrays of empty arrays: equality, copies, and arrays built from a sampler
fn fill<T: Copy>(z: T, f: impl Fn() -> T) -> [T; 5] { let mut b = [z; 5]; for x in &mut b { *x = f() } b }
fn main() {
    let a: [[u8; 0]; 5] = [[], [], [], [], []];
    let b = fill([0u8; 0], || []);
    println!("{} {}", a == b, &a[..] == &b[..]);
    let e: &[[u8; 0]] = &[[], [], [], [], []];
    println!("{} {:?}", &b == e, b);
    let c: [[u32; 2]; 2] = fill([0; 2], || [1, 2])[..2].try_into().unwrap();
    println!("{:?} {}", c, c == [[1, 2], [1, 2]]);
    let u = fill((), || ());
    println!("{}", u == [(); 5]);
}
