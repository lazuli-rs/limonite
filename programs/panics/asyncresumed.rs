// polling an async fn again after it finished: std's panic
use std::future::Future;
use std::task::{Context, Waker};
async fn one() -> u32 { 1 }
fn main() {
    let mut f = Box::pin(one());
    let mut cx = Context::from_waker(Waker::noop());
    println!("{:?}", f.as_mut().poll(&mut cx));
    let _ = f.as_mut().poll(&mut cx);
}
