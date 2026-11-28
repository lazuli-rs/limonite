// the same assertion on a call twice in a row: each call happens (futures' IntoIter test)
struct It(u32);
impl Iterator for It { type Item = u32; fn next(&mut self) -> Option<u32> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } } }
impl ExactSizeIterator for It {}
impl It { fn size_hint2(&self) -> usize { self.0 as usize } }
fn main() {
    let mut it = It(3);
    assert!(it.next().is_some());
    assert_eq!(it.size_hint2(), 2);
    assert!(it.next().is_some());
    assert_eq!(it.size_hint2(), 1);
    assert!(it.next().is_some());
    assert!(it.next().is_none());
    let mut n = 0u32;
    let mut bump = || { n += 1; n };
    assert!(bump() > 0);
    assert!(bump() > 0);
    println!("{} {}", it.size_hint2(), n);
}
