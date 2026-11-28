use std::{cell::RefCell,panic::*};
thread_local!{ static CART: RefCell<Vec<u32>> = RefCell::new(vec![10,20,30]); }
fn main(){ set_hook(Box::new(|_|{})); let r=catch_unwind(||CART.with(|c|{let mut c=c.borrow_mut(); let i=std::hint::black_box(9); c[i]-=5;})); println!("native unwind: caught={} then total={}",r.is_err(),CART.with(|c|c.borrow().iter().sum::<u32>()));}
