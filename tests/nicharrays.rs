// Arrays of one-byte Options with a niche (Option<NonZeroU8>, Option<bool>, Option<FieldlessEnum>) transmuted to and
// from bytes and integers (found by the torture tests, T09 and T10: None, a JS null, was taken for a pointer or read as 0)
use std::mem::transmute; use std::num::NonZeroU8;
#[derive(Clone, Copy, Debug, PartialEq)] enum Tri { A, B, C }
fn main() {
    let a: [u8; 3] = unsafe { transmute([NonZeroU8::new(1), None, NonZeroU8::new(200)]) }; println!("{:?}", a);
    let b: [Option<NonZeroU8>; 3] = unsafe { transmute([0u8, 7, 0]) }; println!("{:?}", b);
    let c: [u8; 3] = unsafe { transmute([Some(true), None, Some(false)]) }; println!("{:?}", c);
    let d: [Option<bool>; 3] = unsafe { transmute([2u8, 1, 0]) }; println!("{:?}", d);
    let e: u32 = unsafe { transmute([NonZeroU8::new(1), None, NonZeroU8::new(2), None]) }; println!("{:#x}", e);
    let ts: [Option<Tri>; 3] = [None, Some(Tri::B), Some(Tri::C)]; let tb: [u8; 3] = unsafe { transmute(ts) }; println!("{:?}", tb);
}
