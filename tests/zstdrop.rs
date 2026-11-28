// Drop on zero-sized values runs (futures-executor's `Enter` guard resets a thread-local in its drop)
use std::cell::Cell;
thread_local! { static ENTERED: Cell<bool> = const { Cell::new(false) }; }
struct Enter { _priv: () }
fn enter() -> Result<Enter, ()> { ENTERED.with(|c| if c.get() { Err(()) } else { c.set(true); Ok(Enter { _priv: () }) }) }
impl Drop for Enter { fn drop(&mut self) { ENTERED.with(|c| { assert!(c.get()); c.set(false) }); println!("left") } }
struct Unit;
impl Drop for Unit { fn drop(&mut self) { println!("unit dropped") } }
fn run<T>(f: impl FnOnce() -> T) -> T { let _e = enter().expect("nested"); f() }
fn main() {
    println!("{}", run(|| 1));
    println!("{}", run(|| 2));
    { let _u = Unit; let _v = [Unit, Unit]; }
    let b: Box<Unit> = Box::new(Unit);
    drop(b);
    let o = Some(Unit);
    drop(o);
    println!("end");
}
