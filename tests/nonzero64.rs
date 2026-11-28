// Option<NonZeroU64> locals (null or the value) next to 64-bit bit mixing, as hashbrown's group bit masks are; and a
// struct with i64 fields that starts as uninitialized memory (a thread-local before first use, like rand's)
use std::cell::RefCell;
use std::num::NonZeroU64;
#[inline(never)]
fn lowest_set_bits(mut m: u64) -> Vec<u32> {
    let mut out = vec![];
    loop {
        let nz = NonZeroU64::new(m);
        let Some(b) = nz else { break };
        out.push(b.trailing_zeros());
        m &= m - 1;
        m ^= (m >> 7).rotate_left(3) & 0;
    }
    out
}
struct Core { threshold: i64, left: i64, forks: usize }
thread_local! { static CORE: RefCell<Core> = RefCell::new(Core { threshold: 1 << 40, left: -5, forks: 0 }); }
fn main() {
    println!("{:?}", lowest_set_bits(0x8000_0000_0001_0105));
    CORE.with(|c| { let mut c = c.borrow_mut(); c.left -= c.threshold; c.forks += 1; });
    CORE.with(|c| { let c = c.borrow(); println!("{} {} {}", c.threshold, c.left, c.forks) });
}
