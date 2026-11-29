// T32 (docs/TORTURE.md): a RefCell borrowed while mutably borrowed, through nested #[track_caller] helpers, after borrows that are released properly
use std::cell::RefCell;
use std::rc::Rc;

#[track_caller]
fn read(c: &RefCell<Vec<u32>>) -> u32 { c.borrow().iter().sum() }
#[track_caller]
fn read_via(c: &RefCell<Vec<u32>>) -> u32 { read(c) }

fn main() {
    let shared = Rc::new(RefCell::new(vec![1u32, 2, 3]));
    let other = Rc::clone(&shared);
    shared.borrow_mut().push(4);
    println!("sum {}", read_via(&other));
    {
        let a = other.borrow();
        let b = shared.borrow();
        println!("two readers {} {} try_mut {}", a.len(), b.len(), shared.try_borrow_mut().is_err());
    }
    {
        let mut w = shared.borrow_mut();
        w.retain(|x| x % 2 == 0);
        println!("try_borrow while writing: {}", other.try_borrow().is_err());
    }
    println!("after {:?}", other.borrow());
    let guard = shared.borrow_mut();
    println!("held {:?}", *guard);
    println!("{}", read_via(&other));
}
