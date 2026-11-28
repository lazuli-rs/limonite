// Many raw allocations whose addresses are taken, then freed: address ranges are reused, and it stays fast
// (the harness gives each program 20 seconds; quadratic bookkeeping here once took minutes).
use std::alloc::{alloc, dealloc, Layout};
use std::collections::VecDeque;
fn main() {
    let l = Layout::from_size_align(64, 8).unwrap();
    let (mut sum, mut live) = (0u64, VecDeque::new());
    for i in 0..100_000u64 {
        let p = unsafe { alloc(l) };
        unsafe { *p = (i % 251) as u8 }
        sum += (p as usize % 8) as u64 + unsafe { *p } as u64;
        live.push_back(p);
        // many alive at once: freeing must not cost time in proportion to them
        if live.len() > 20_000 { let q = live.pop_front().unwrap(); unsafe { dealloc(q, l) } }
    }
    for q in live { unsafe { dealloc(q, l) } }
    println!("{sum}");
}
