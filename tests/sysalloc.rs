// std's System allocator used directly, and thread-locals with destructors (std keeps their list in a System Vec).
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
struct Noisy(&'static str);
impl Drop for Noisy { fn drop(&mut self) { println!("drop {}", self.0) } }
thread_local! { static LOG: RefCell<Vec<String>> = RefCell::new(vec![]); static N: Noisy = Noisy("tls"); }
fn main() {
    unsafe {
        let l = Layout::from_size_align(16, 4).unwrap();
        let p = System.alloc(l);
        for i in 0..16 { *p.add(i) = i as u8 }
        let q = System.realloc(p, l, 32);
        println!("{} {}", *q.add(15), q.is_null());
        System.dealloc(q, Layout::from_size_align(32, 4).unwrap());
    }
    LOG.with(|l| l.borrow_mut().push("a".into()));
    N.with(|n| println!("{}", n.0));
    println!("{:?} {:?}", LOG.with(|l| l.borrow().clone()), std::thread::current().name());
    // written through std's own stdout buffer, which only std's cleanup flushes at exit
    use std::io::Write;
    let mut out = std::io::stdout();
    write!(out, "no newline at the end").unwrap();
}
