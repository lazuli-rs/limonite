use std::cell::RefCell;
fn main() { let c = RefCell::new(5); let _a = c.borrow_mut(); println!("held"); let _b = c.borrow_mut(); }
