// a static read again after it was written must not reuse what was known before the write
use std::cell::Cell;
thread_local! { static FLAG: Cell<bool> = const { Cell::new(false) }; }
static mut COUNT: u32 = 0;
#[inline(never)] fn noop(x: u32) -> u32 { std::hint::black_box(x) }
fn main() {
    for round in 0..3 {
        if FLAG.get() { println!("already set in round {round}"); return }
        FLAG.set(true);
        let mut polls = 0;
        loop { polls += 1; if noop(polls) >= 2 { break } }
        assert!(FLAG.get());
        FLAG.set(false);
        unsafe { COUNT += 1; if COUNT > 5 { return } }
        println!("round {round}: {polls} polls, {}", unsafe { COUNT });
    }
}
