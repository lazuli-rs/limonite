// u64/i64 struct fields stored as two halves: arithmetic, clone, Debug, ordering, signed values, `&mut` access,
// structs in vectors and in closures, and std's Duration
use std::time::Duration;
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
struct Acc { total: u64, delta: i64, count: u32 }
struct Xo { s0: u64, s1: u64, s2: u64, s3: u64 }
impl Xo {
    fn next(&mut self) -> u64 {
        let r = self.s1.wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s1 << 17;
        self.s2 ^= self.s0; self.s3 ^= self.s1; self.s1 ^= self.s2; self.s0 ^= self.s3; self.s2 ^= t; self.s3 = self.s3.rotate_left(45);
        r
    }
}
fn bump(a: &mut Acc, by: u64) { a.total = a.total.wrapping_add(by); a.delta -= by as i64; a.count += 1; }
fn biggest(v: &[Acc]) -> Option<&Acc> { v.iter().max() }
fn main() {
    let mut x = Xo { s0: 1, s1: 2, s2: 3, s3: u64::MAX };
    let r: Vec<u64> = (0..4).map(|_| x.next()).collect();
    println!("{r:x?} {:x}", x.s3);
    let mut a = Acc { total: u64::MAX - 1, delta: i64::MIN + 5, count: 0 };
    bump(&mut a, 3);
    let b = a.clone();
    bump(&mut a, 1 << 40);
    println!("{a:?} {b:?} {} {}", a > b, a == b.clone());
    let mut v = vec![Acc::default(), b.clone(), Acc { total: 7, delta: -7, count: 9 }];
    v[0].total = 1 << 63;
    v[2].delta *= 3;
    println!("{:?} {:?}", biggest(&v), v[2]);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    use std::hash::{Hash, Hasher};
    a.hash(&mut h);
    println!("{:x}", h.finish());
    let capture = move || a.total.count_ones() + a.delta.leading_zeros();
    println!("{}", capture());
    let d = Duration::from_secs(u64::MAX / 2) + Duration::from_millis(1500);
    println!("{:?} {} {}", d.checked_add(Duration::from_secs(1)).map(|d| d.as_secs()), d.as_secs(), d.subsec_nanos());
    let mut ds = vec![Duration::from_secs(3), Duration::from_nanos(1), Duration::from_secs(1 << 40)];
    ds.sort();
    println!("{ds:?}");
}
