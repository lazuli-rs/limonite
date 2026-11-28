#![crate_type="cdylib"]
use std::cell::RefCell;
thread_local!{ static CART: RefCell<Vec<u32>> = RefCell::new(vec![10,20,30]); }
#[no_mangle] pub extern "C" fn add(p:u32){ CART.with(|c| c.borrow_mut().push(p)) }
#[no_mangle] pub extern "C" fn total()->u32{ CART.with(|c| c.borrow().iter().sum()) }
// A click handler with a bug: index past the end while the cart is mutably borrowed.
#[no_mangle] pub extern "C" fn apply_discount(i:usize){ CART.with(|c|{ let mut c=c.borrow_mut(); c[i]-=5; }) }
// Same bug, but nothing was borrowed when it panicked.
#[no_mangle] pub extern "C" fn bad_unborrowed(i:usize)->u32{ let v=[1u32,2]; v[i] }
