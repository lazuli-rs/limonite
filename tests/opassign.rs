// Operators forwarded to their assigning forms (num-bigint's pattern): `&a ^ &b` clones the longer one, then `^=`.
use std::ops::{BitXor, BitXorAssign, Mul, MulAssign};
#[derive(Clone, Debug, PartialEq)]
enum Digits { Inline(Option<u32>), Heap(Vec<u32>) }
#[derive(Clone, Debug, PartialEq)]
struct Big { neg: bool, d: Digits }
impl Digits {
    fn len(&self) -> usize { match self { Digits::Inline(x) => x.is_some() as usize, Digits::Heap(v) => v.len() } }
    fn as_mut(&mut self) -> &mut [u32] { match self { Digits::Inline(Some(x)) => std::slice::from_mut(x), Digits::Inline(None) => &mut [], Digits::Heap(v) => v } }
    fn as_ref(&self) -> &[u32] { match self { Digits::Inline(Some(x)) => std::slice::from_ref(x), Digits::Inline(None) => &[], Digits::Heap(v) => v } }
}
impl BitXorAssign<&Big> for Big {
    fn bitxor_assign(&mut self, o: &Big) {
        match (self.neg, o.neg) {
            (false, false) => { for (a, b) in self.d.as_mut().iter_mut().zip(o.d.as_ref()) { *a ^= *b } }
            (true, true) => { for (a, b) in self.d.as_mut().iter_mut().zip(o.d.as_ref()) { *a = (!*a).wrapping_add(1) ^ (!*b).wrapping_add(1) } self.neg = false }
            _ => { self.neg = !self.neg; for (a, b) in self.d.as_mut().iter_mut().zip(o.d.as_ref()) { *a ^= *b } }
        }
    }
}
impl BitXor<&Big> for Big { type Output = Big; #[inline] fn bitxor(mut self, o: &Big) -> Big { self ^= o; self } }
impl BitXor<&Big> for &Big {
    type Output = Big;
    fn bitxor(self, o: &Big) -> Big { if self.d.len() >= o.d.len() { self.clone() ^ o } else { o.clone() ^ self } }
}
impl MulAssign<u32> for Big { fn mul_assign(&mut self, k: u32) { for a in self.d.as_mut() { *a = a.wrapping_mul(k) } if k == 0 { self.neg = false } } }
impl Mul<u32> for Big { type Output = Big; #[inline] fn mul(mut self, k: u32) -> Big { self *= k; self } }
impl Mul<u32> for &Big { type Output = Big; fn mul(self, k: u32) -> Big { self.clone() * k } }
fn main() {
    let a = Big { neg: true, d: Digits::Inline(Some(std::hint::black_box(0x8000_0000))) };
    let b = a.clone();
    println!("{:?}", &a ^ &b);
    let c = Big { neg: false, d: Digits::Heap(vec![1, 2, 3]) };
    let e = Big { neg: false, d: Digits::Inline(Some(7)) };
    println!("{:?} {:?}", &c ^ &e, &e ^ &c);
    println!("{:?} {:?}", &c * 0, &a * 3);
}
