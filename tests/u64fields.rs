// Structs of u64 counters added and subtracted in place (ropey's TextInfo), alongside bit mixing that makes the
// function's 64-bit values 32-bit pairs.
use std::ops::{Add, AddAssign, Sub, SubAssign};
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Info { bytes: u64, chars: u64, breaks: u64 }
impl Add for Info { type Output = Info; fn add(self, o: Info) -> Info { Info { bytes: self.bytes + o.bytes, chars: self.chars + o.chars, breaks: self.breaks + o.breaks } } }
impl AddAssign for Info { fn add_assign(&mut self, o: Info) { *self = *self + o } }
impl Sub for Info { type Output = Info; fn sub(self, o: Info) -> Info { Info { bytes: self.bytes - o.bytes, chars: self.chars - o.chars, breaks: self.breaks - o.breaks } } }
impl SubAssign for Info { fn sub_assign(&mut self, o: Info) { *self = *self - o } }
fn info(s: &str) -> Info { Info { bytes: s.len() as u64, chars: s.chars().count() as u64, breaks: s.matches('\n').count() as u64 } }
#[inline(never)]
fn total(parts: &[&str]) -> (Info, u64) {
    let mut acc = Info::default();
    let mut h = 0xcbf29ce484222325u64;
    for p in parts {
        acc += info(p);
        h = (h ^ acc.bytes).wrapping_mul(0x100000001b3).rotate_left(5);
        if acc.chars > 40 { acc -= Info { bytes: 1, chars: 1, breaks: 0 } }
    }
    (acc, h)
}
struct Node { info: Info, kids: Vec<Node> }
fn sum(n: &Node) -> Info { let mut t = n.info; for k in &n.kids { t += sum(k) } t }
fn main() {
    let parts = ["hello ", "wörld\n", "こんにちは", "\r\n", "tail text here that is longer", "x"];
    println!("{:?}", total(&parts));
    let leaf = |s: &str| Node { info: info(s), kids: vec![] };
    let tree = Node { info: Info::default(), kids: vec![leaf("abc"), Node { info: info("\n"), kids: vec![leaf("日本"), leaf("de")] }] };
    println!("{:?}", sum(&tree));
}
