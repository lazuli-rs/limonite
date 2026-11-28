// Rust async without any runtime: a loop around poll with a no-op waker
use std::future::Future;
use std::pin::{pin, Pin};
use std::task::{Context, Poll, Waker};

fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    let mut polls = 0;
    loop {
        polls += 1;
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { println!("  ({polls} polls)"); return v }
    }
}

/// Pending the first time, ready the second
struct YieldOnce(bool);
impl Future for YieldOnce {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 { Poll::Ready(()) } else { self.0 = true; cx.waker().wake_by_ref(); Poll::Pending }
    }
}

async fn add(a: u32, b: u32) -> u32 { YieldOnce(false).await; a + b }

async fn sum(xs: &[u32]) -> u32 {
    let mut t = 0;
    for x in xs { t = add(t, *x).await; }
    t
}

async fn parse(s: &str) -> Result<u32, std::num::ParseIntError> {
    let n: u32 = s.parse()?;
    YieldOnce(false).await;
    Ok(n * 2)
}

async fn early(n: u32) -> &'static str {
    if n == 0 { return "zero" }
    YieldOnce(false).await;
    if n > 10 { "big" } else { "small" }
}

struct Noisy(&'static str);
impl Drop for Noisy { fn drop(&mut self) { println!("  drop {}", self.0) } }

async fn holds() -> u32 {
    let _a = Noisy("a");
    YieldOnce(false).await;
    let _b = Noisy("b");
    YieldOnce(false).await;
    7
}

async fn borrow_across() -> usize {
    let v = vec![String::from("x"), String::from("yy")];
    let first = &v[1];
    YieldOnce(false).await;
    first.len() + v.len()
}

fn main() {
    println!("{}", block_on(add(2, 3)));
    println!("{}", block_on(sum(&[1, 2, 3, 4])));
    println!("{:?}", block_on(parse("21")));
    println!("{:?}", block_on(parse("x")).is_err());
    println!("{} {}", block_on(early(0)), block_on(early(50)));
    println!("{}", block_on(holds()));
    println!("{}", block_on(borrow_across()));
    // dropped part-way: only what was alive at that state is dropped
    {
        let mut f = Box::pin(holds());
        let mut cx = Context::from_waker(Waker::noop());
        let _ = f.as_mut().poll(&mut cx);
        println!("  dropping after one poll");
    }
    let b = block_on(async { let x = add(1, 1).await; x * 10 });
    println!("{b}");
}
