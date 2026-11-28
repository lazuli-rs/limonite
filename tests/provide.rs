// Error::provide and request_ref/request_value (std's Request wraps an unsized Tagged<dyn Erased>; anyhow's backtraces)
#![feature(error_generic_member_access)]
use std::error::{request_ref, request_value, Error, Request};
use std::fmt;

#[derive(Debug)]
struct Code(u32);
#[derive(Debug)]
struct Failed { code: Code, note: String }
impl fmt::Display for Failed { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "failed") } }
impl Error for Failed {
    fn provide<'a>(&'a self, r: &mut Request<'a>) {
        r.provide_ref::<Code>(&self.code).provide_value::<usize>(self.note.len()).provide_ref::<str>(&self.note);
    }
}
fn main() {
    let e = Failed { code: Code(42), note: "disk full".into() };
    println!("{:?}", request_ref::<Code>(&e));
    println!("{:?}", request_value::<usize>(&e));
    println!("{:?}", request_ref::<str>(&e));
    println!("{:?}", request_value::<u8>(&e));
    let d: &dyn Error = &e;
    println!("{:?}", request_ref::<Code>(d).map(|c| c.0));
}
