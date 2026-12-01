// References to objects kept as fields, stored and read back before their addresses are taken (docs/STORED.md)
use std::cell::Cell;
use std::mem::offset_of;
#[derive(Debug)] struct P { x: u32, y: u32 }
struct W { tag: u64, a: P, b: P }
struct Holder<'a> { first: &'a P, more: Vec<&'a P>, last: Cell<Option<&'a P>> }
fn main() {
    let ws = vec![W { tag: 1, a: P { x: 1, y: 2 }, b: P { x: 3, y: 4 } }, W { tag: 2, a: P { x: 5, y: 6 }, b: P { x: 7, y: 8 } }];
    let h = Holder { first: &ws[1].b, more: vec![&ws[0].a, &ws[1].a], last: Cell::new(None) };
    h.last.set(Some(&ws[0].b));
    let base = ws.as_ptr() as usize;
    let off = |p: &P| p as *const P as usize - base;
    println!("first {} more {:?} last {}", off(h.first), h.more.iter().map(|p| off(p)).collect::<Vec<_>>(), off(h.last.get().unwrap()));
    println!("offsets a {} b {} size {}", offset_of!(W, a), offset_of!(W, b), std::mem::size_of::<W>());
    let lone = Box::new(W { tag: 3, a: P { x: 9, y: 9 }, b: P { x: 0, y: 0 } });
    let r: Vec<&P> = vec![&lone.b];
    println!("boxed b {}", r[0] as *const P as usize - &*lone as *const W as usize);
    println!("{}", h.first.x + h.more[1].y + ws[0].tag as u32);
}
