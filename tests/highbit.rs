// the top bit of a u32/usize as a flag (futures-channel's OPEN_MASK): masks, comparisons, and decoding
use std::sync::atomic::{AtomicUsize, Ordering};
const OPEN_MASK: usize = usize::MAX - (usize::MAX >> 1);
const MAX_CAPACITY: usize = !OPEN_MASK;
#[derive(Debug)]
struct State { is_open: bool, num_messages: usize }
#[inline(never)]
fn decode(num: usize) -> State { State { is_open: num & OPEN_MASK == OPEN_MASK, num_messages: num & MAX_CAPACITY } }
#[inline(never)]
fn encode(s: &State) -> usize { let mut n = s.num_messages; if s.is_open { n |= OPEN_MASK } n }
fn main() {
    let a = AtomicUsize::new(OPEN_MASK);
    println!("{:?}", decode(a.load(Ordering::SeqCst)));
    let cur = a.fetch_add(1, Ordering::SeqCst);
    println!("{:?} {:?}", decode(cur), decode(a.load(Ordering::SeqCst)));
    let s = decode(a.load(Ordering::SeqCst));
    println!("{} {}", encode(&s), encode(&State { is_open: false, num_messages: 3 }));
    let x: u32 = std::hint::black_box(0x8000_0003);
    println!("{} {} {} {}", x & 0x8000_0000 == 0x8000_0000, x & 0x8000_0000, (x & 0x8000_0000) >> 31, x | 0x8000_0000);
    let y: u32 = std::hint::black_box(5);
    println!("{} {}", y | (1 << 31), (y ^ 0xffff_ffff) & 0x8000_0001);
    let st = a.load(Ordering::SeqCst) & !OPEN_MASK;
    println!("{st}");
    let _ = a.compare_exchange(OPEN_MASK + 1, 1, Ordering::SeqCst, Ordering::SeqCst);
    println!("{:?}", decode(a.load(Ordering::SeqCst)));
}
