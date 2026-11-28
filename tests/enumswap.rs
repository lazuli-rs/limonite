// Replacing an enum through &mut self from inside a match on it (num-bigint's BigDigits does this).
#[derive(Debug, Clone)]
enum Digits { Inline(Option<u32>), Heap(Vec<u32>) }
impl Digits {
    #[inline(always)]
    fn push(&mut self, y: u32) {
        match self {
            Digits::Inline(x @ None) => *x = Some(y),
            Digits::Inline(Some(x)) => *self = Digits::Heap([*x, y].to_vec()),
            Digits::Heap(xs) => xs.push(y),
        }
    }
    fn as_mut(&mut self) -> &mut [u32] {
        match self { Digits::Inline(None) => &mut [], Digits::Inline(Some(x)) => std::slice::from_mut(x), Digits::Heap(v) => v }
    }
    fn len(&self) -> usize { match self { Digits::Inline(None) => 0, Digits::Inline(Some(_)) => 1, Digits::Heap(v) => v.len() } }
}
struct Num { data: Digits }
// one field, so it is represented by the enum itself
pub struct Big(Digits);
#[inline(never)]
fn mul_big(a: &mut Big, b: u32) {
    let mut carry = 0u64;
    for d in a.0.as_mut() { let t = *d as u64 * b as u64 + carry; *d = t as u32; carry = t >> 32; }
    if carry != 0 { a.0.push(carry as u32) }
}
fn mul(n: &mut Num, k: u32) {
    let mut carry = 0u64;
    for d in n.data.as_mut() { let t = *d as u64 * k as u64 + carry; *d = t as u32; carry = t >> 32; }
    if carry != 0 { n.data.push(carry as u32) }
}
fn main() {
    let mut d = Digits::Inline(None);
    for i in 1..5 { d.push(i * 10); println!("{d:?} {}", d.len()) }
    let mut n = Num { data: Digits::Inline(Some(1)) };
    for i in 1..16 { mul(&mut n, i); println!("{i} {:?}", n.data) }
    let mut big = Big(Digits::Inline(Some(1)));
    for i in 1..16 { mul_big(&mut big, i); println!("big {i} {:?}", big.0) }
    let mut e = Digits::Inline(Some(7));
    if let Digits::Inline(Some(x)) = &mut e { *x += 1 }
    let r = &mut e;
    *r = Digits::Heap(vec![1]);
    r.push(2);
    println!("{e:?}");
}
