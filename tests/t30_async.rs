// T30 (docs/TORTURE.md): async on a hand-written executor (no-op waker, polling in a loop): joined futures over borrowed state, a future dropped mid-poll, select of two futures, locals saved across awaits
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::{pin, Pin};
use std::task::{Context, Poll, Waker};

// Pending a given number of times, then ready
struct Yield(u32);
impl Future for Yield {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 == 0 { Poll::Ready(()) } else { self.0 -= 1; cx.waker().wake_by_ref(); Poll::Pending }
    }
}
fn yield_n(n: u32) -> Yield { Yield(n) }

// Polls until ready, counting the polls
fn block_on<F: Future>(f: F) -> (F::Output, u32) {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    let mut polls = 0;
    loop {
        polls += 1;
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return (v, polls) }
        assert!(polls < 10_000);
    }
}

// join of two futures: each polled until it is done, its output kept
struct Join<A: Future, B: Future> { a: Pin<Box<A>>, b: Pin<Box<B>>, ra: Option<A::Output>, rb: Option<B::Output> }
fn join<A: Future, B: Future>(a: A, b: B) -> Join<A, B> { Join { a: Box::pin(a), b: Box::pin(b), ra: None, rb: None } }
impl<A: Future, B: Future> Future for Join<A, B> where A::Output: Unpin, B::Output: Unpin {
    type Output = (A::Output, B::Output);
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = &mut *self;
        if this.ra.is_none() { if let Poll::Ready(v) = this.a.as_mut().poll(cx) { this.ra = Some(v) } }
        if this.rb.is_none() { if let Poll::Ready(v) = this.b.as_mut().poll(cx) { this.rb = Some(v) } }
        if this.ra.is_some() && this.rb.is_some() { Poll::Ready((this.ra.take().unwrap(), this.rb.take().unwrap())) } else { Poll::Pending }
    }
}
// join of many boxed futures
async fn join_all<T>(mut fs: Vec<Pin<Box<dyn Future<Output = T> + '_>>>) -> Vec<T> {
    let mut out: Vec<Option<T>> = fs.iter().map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut all = true;
        for (f, o) in fs.iter_mut().zip(out.iter_mut()) {
            if o.is_none() { match f.as_mut().poll(cx) { Poll::Ready(v) => *o = Some(v), Poll::Pending => all = false } }
        }
        if all { Poll::Ready(()) } else { Poll::Pending }
    }).await;
    out.into_iter().map(Option::unwrap).collect()
}

enum Either<L, R> { Left(L), Right(R) }
// select: polls both, the first ready wins and the other is dropped where it stands
async fn select<A: Future, B: Future>(a: A, b: B) -> Either<A::Output, B::Output> {
    let mut a = pin!(a);
    let mut b = pin!(b);
    std::future::poll_fn(move |cx| {
        if let Poll::Ready(v) = a.as_mut().poll(cx) { return Poll::Ready(Either::Left(v)) }
        if let Poll::Ready(v) = b.as_mut().poll(cx) { return Poll::Ready(Either::Right(v)) }
        Poll::Pending
    }).await
}

struct Guard<'a> { name: &'static str, log: &'a RefCell<Vec<String>> }
impl Drop for Guard<'_> { fn drop(&mut self) { self.log.borrow_mut().push(format!("drop {}", self.name)) } }

// a worker over borrowed state: a shared counter, a log, and a slice it reads
async fn worker<'a>(id: u32, steps: u32, total: &'a Cell<u64>, log: &'a RefCell<Vec<String>>, data: &'a [u64]) -> u64 {
    let _g = Guard { name: ["w0", "w1", "w2", "w3"][id as usize % 4], log };
    let mut acc = 0u64;
    let mut seen = Vec::new();
    for s in 0..steps {
        let v = data[(id as usize * 7 + s as usize) % data.len()];
        acc = acc.wrapping_mul(31).wrapping_add(v);
        seen.push(v as u8);
        total.set(total.get() + v);
        log.borrow_mut().push(format!("w{id} step {s} total {}", total.get()));
        yield_n(id % 3).await;
    }
    log.borrow_mut().push(format!("w{id} done seen {:?}", seen));
    acc
}

// many kinds of locals alive across awaits
async fn locals(seed: u64) -> String {
    let a: u64 = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let b: i128 = -(seed as i128) << 70;
    let s = format!("s{seed}");
    let arr = [seed as u8; 5];
    let boxed: Box<dyn Fn(u64) -> u64> = Box::new(move |x| x ^ a);
    yield_n(2).await;
    let mut v = vec![a, a >> 32];
    let r = &mut v;
    r.push(arr.iter().map(|&x| x as u64).sum());
    yield_n(1).await;
    let f = seed as f32 / 3.0;
    let o: Option<Box<u32>> = if seed % 2 == 0 { Some(Box::new(seed as u32)) } else { None };
    yield_n(1).await;
    format!("{s} {:x} {} {:?} {} {:?} {:?}", a, b, v, boxed(seed), f, o)
}

// recursion through Box::pin
fn fib(n: u32) -> Pin<Box<dyn Future<Output = u64>>> {
    Box::pin(async move {
        if n < 2 { return n as u64 }
        yield_n(1).await;
        let a = fib(n - 1).await;
        let b = fib(n - 2).await;
        a + b
    })
}

fn main() {
    let total = Cell::new(0u64);
    let log = RefCell::new(Vec::new());
    let data: Vec<u64> = (1..=13).map(|i| i * i * 1000 + i).collect();

    // two workers joined over the same borrowed state
    let ((a, b), polls) = block_on(join(worker(1, 4, &total, &log, &data), worker(2, 3, &total, &log, &data)));
    println!("join {} {} polls {} total {}", a, b, polls, total.get());
    for l in log.borrow_mut().drain(..) { println!("  {l}") }

    // four through join_all, with boxed dyn futures borrowing locals
    let mut extra = vec![0u32; 4];
    {
        let ex = RefCell::new(&mut extra);
        let ex = &ex;
        let fs: Vec<Pin<Box<dyn Future<Output = u64> + '_>>> = (0..4u32).map(|i| -> Pin<Box<dyn Future<Output = u64> + '_>> {
            let (total, log, data) = (&total, &log, &data[..]);
            Box::pin(async move { let r = worker(i, i + 1, total, log, data).await; ex.borrow_mut()[i as usize] = r as u32; r })
        }).collect();
        let (rs, polls) = block_on(join_all(fs));
        println!("join_all {:?} polls {}", rs, polls);
    }
    println!("extra {:?} total {}", extra, total.get());
    println!("log lines {} last {:?}", log.borrow().len(), log.borrow().last());
    log.borrow_mut().clear();

    // dropped mid-poll: polled a few times, then dropped while suspended; its guard and locals go then
    {
        let mut f = Box::pin(async {
            let _g1 = Guard { name: "outer", log: &log };
            let v = vec![1, 2, 3];
            yield_n(1).await;
            {
                let _g2 = Guard { name: "inner", log: &log };
                yield_n(5).await;
                log.borrow_mut().push(format!("never {:?}", v));
            }
            7
        });
        let mut cx = Context::from_waker(Waker::noop());
        for i in 0..4 {
            let p = f.as_mut().poll(&mut cx);
            log.borrow_mut().push(format!("poll {i} ready {}", p.is_ready()));
        }
        log.borrow_mut().push("dropping".into());
        drop(f);
        log.borrow_mut().push("dropped".into());
    }
    println!("mid-poll {:?}", log.borrow());
    log.borrow_mut().clear();

    // a future dropped before its first poll runs no code, but still drops its captures
    {
        let g = Guard { name: "captured", log: &log };
        let f = async move { let _g = g; yield_n(1).await; };
        log.borrow_mut().push("made".into());
        drop(f);
    }
    println!("unpolled {:?}", log.borrow());
    log.borrow_mut().clear();

    // select: the faster wins, the slower is dropped mid-poll
    for (na, nb) in [(1u32, 4u32), (5, 2), (3, 3)] {
        let fa = async { let _g = Guard { name: "a", log: &log }; yield_n(na).await; na * 10 };
        let fb = async { let _g = Guard { name: "b", log: &log }; yield_n(nb).await; format!("b{nb}") };
        let (r, polls) = block_on(select(fa, fb));
        let r = match r { Either::Left(x) => format!("left {x}"), Either::Right(s) => format!("right {s}") };
        println!("select {na} {nb}: {r} polls {polls} {:?}", log.borrow());
        log.borrow_mut().clear();
    }
    // a select inside a loop that keeps a running total in an outer borrowed cell
    let sum = Cell::new(0u32);
    let (n, polls) = block_on(async {
        let mut rounds = 0;
        while sum.get() < 50 {
            let sum = &sum;
            let r = select(async { yield_n(rounds % 3).await; sum.set(sum.get() + 7); 7 }, async { yield_n(1).await; sum.set(sum.get() + 3); 3 }).await;
            rounds += 1;
            if let Either::Right(_) = r { sum.set(sum.get() + 1) }
        }
        rounds
    });
    println!("loop select rounds {n} polls {polls} sum {}", sum.get());

    // locals saved across awaits, several futures interleaved
    let (outs, polls) = block_on(join(join(locals(3), locals(4)), locals(u64::MAX)));
    println!("locals {:?} polls {polls}", outs);
    let (f, polls) = block_on(fib(12));
    println!("fib {f} polls {polls}");
    // an async closure borrowing mutably
    let mut hist = Vec::new();
    {
        let mut push = async |x: u32| { yield_n(1).await; hist.push(x * x); hist.len() };
        let (n, _) = block_on(async { push(3).await + push(4).await + push(5).await });
        println!("closure {n}");
    }
    println!("hist {:?}", hist);
    // ready, pending and poll_fn
    let (v, polls) = block_on(async { Yield(3).await; std::future::ready(5).await + std::future::poll_fn(|_| Poll::Ready(2)).await });
    println!("ready {v} polls {polls}");
}
