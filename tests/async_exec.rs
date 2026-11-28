// Rust async with real wakers: a single-threaded executor, a oneshot channel, spawned tasks, boxed recursion,
// dyn futures, async closures, async trait methods and a select that drops the loser
use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};

type Task = Pin<Box<dyn Future<Output = ()>>>;
struct Woken { id: usize, queue: Arc<Mutex<VecDeque<usize>>> }
impl Wake for Woken { fn wake(self: Arc<Self>) { self.queue.lock().unwrap().push_back(self.id) } }

struct Exec { tasks: Vec<Option<Task>>, queue: Arc<Mutex<VecDeque<usize>>> }
impl Exec {
    fn new() -> Self { Exec { tasks: vec![], queue: Arc::new(Mutex::new(VecDeque::new())) } }
    fn spawn(&mut self, f: impl Future<Output = ()> + 'static) { self.tasks.push(Some(Box::pin(f))); self.queue.lock().unwrap().push_back(self.tasks.len() - 1) }
    fn run(&mut self) -> usize {
        let mut polls = 0;
        loop {
            let next = self.queue.lock().unwrap().pop_front();
            let Some(id) = next else { break };
            let Some(t) = self.tasks[id].as_mut() else { continue };
            let waker = Waker::from(Arc::new(Woken { id, queue: self.queue.clone() }));
            polls += 1;
            if t.as_mut().poll(&mut Context::from_waker(&waker)).is_ready() { self.tasks[id] = None }
        }
        polls
    }
}

struct Shared<T> { value: Option<T>, waker: Option<Waker> }
struct Sender<T>(Rc<RefCell<Shared<T>>>);
struct Receiver<T>(Rc<RefCell<Shared<T>>>);
fn oneshot<T>() -> (Sender<T>, Receiver<T>) { let s = Rc::new(RefCell::new(Shared { value: None, waker: None })); (Sender(s.clone()), Receiver(s)) }
impl<T> Sender<T> { fn send(self, v: T) { let mut s = self.0.borrow_mut(); s.value = Some(v); if let Some(w) = s.waker.take() { w.wake() } } }
impl<T> Future for Receiver<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let mut s = self.0.borrow_mut();
        match s.value.take() { Some(v) => Poll::Ready(v), None => { s.waker = Some(cx.waker().clone()); Poll::Pending } }
    }
}

fn fib(n: u32) -> Pin<Box<dyn Future<Output = u64>>> {
    Box::pin(async move { if n < 2 { n as u64 } else { fib(n - 1).await + fib(n - 2).await } })
}

trait Source { async fn get(&self, k: u32) -> String; }
struct Words;
impl Source for Words { async fn get(&self, k: u32) -> String { format!("w{k}") } }

struct Noisy(&'static str);
impl Drop for Noisy { fn drop(&mut self) { println!("drop {}", self.0) } }

/// the first of two futures to finish; the other is dropped
async fn select<A: Future<Output = u32>, B: Future<Output = u32>>(a: A, b: B) -> (char, u32) {
    let mut a = Box::pin(a);
    let mut b = Box::pin(b);
    std::future::poll_fn(move |cx| {
        if let Poll::Ready(v) = a.as_mut().poll(cx) { return Poll::Ready(('a', v)) }
        if let Poll::Ready(v) = b.as_mut().poll(cx) { return Poll::Ready(('b', v)) }
        Poll::Pending
    }).await
}

fn main() {
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let mut ex = Exec::new();
    let (tx, rx) = oneshot::<u32>();
    let (tx2, rx2) = oneshot::<String>();
    let l = log.clone();
    ex.spawn(async move { let v = rx.await; l.borrow_mut().push(format!("got {v}")); tx2.send(format!("{}!", v * 2)); });
    let l = log.clone();
    ex.spawn(async move { let s = rx2.await; l.borrow_mut().push(format!("then {s}")); });
    let l = log.clone();
    ex.spawn(async move { l.borrow_mut().push("sending".into()); tx.send(21); });
    let l = log.clone();
    ex.spawn(async move { let n = fib(10).await; l.borrow_mut().push(format!("fib {n}")); });
    let l = log.clone();
    let double = async |x: u32| x * 2;
    ex.spawn(async move { let a = double(4).await; let w = Words.get(a).await; l.borrow_mut().push(w); });
    let l = log.clone();
    ex.spawn(async move {
        let (rx_never, _keep) = { let (t, r) = oneshot::<u32>(); (r, t) };
        let quick = async { let _n = Noisy("quick"); 5 };
        let slow = async move { let _n = Noisy("slow"); rx_never.await };
        let r = select(slow, quick).await;
        l.borrow_mut().push(format!("select {r:?}"));
    });
    let l = log.clone();
    ex.spawn(async move {
        let futs: Vec<Pin<Box<dyn Future<Output = u64>>>> = vec![Box::pin(async { 1 }), fib(7), Box::pin(std::future::ready(3))];
        let mut t = 0;
        for f in futs { t += f.await }
        l.borrow_mut().push(format!("dyn {t}"));
    });
    let polls = ex.run();
    for e in log.borrow().iter() { println!("{e}") }
    println!("{polls} polls, {} tasks left", ex.tasks.iter().filter(|t| t.is_some()).count());
}

