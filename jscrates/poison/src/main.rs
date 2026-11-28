// After a Rust callback panics and JS catches it, Rust is "poisoned": every later call from JS into Rust throws
// RustPoisoned at once (DESIGN.md 6), since the panic may have left its state half-changed.
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

unsafe extern "C" {
    /// calls `f(i)` for i = 0, 1, 2, catching what each call throws, and logs the outcomes
    #[link_name = "js:= [0, 1, 2].map((i) => { try { return \"ok \" + $0(i); } catch (e) { return e.constructor.name + \": \" + e.message.split(\"\\n\")[0]; } }).join(\"\\n\")"]
    fn call_three(f: &JsValue) -> String;
}

fn main() {
    let log = Rc::new(RefCell::new(vec![]));
    let l = log.clone();
    let f = Closure::<dyn FnMut(u32) -> u32>::new(move |i: u32| {
        let mut v = l.borrow_mut();
        v.push(i);
        if i == 1 { panic!("callback {i} failed") }
        i * 10
    });
    let out = unsafe { call_three(f.as_ref()) };
    println!("{out}");
    println!("calls that ran: {:?}", log.try_borrow().map(|v| v.clone()).map_err(|_| "still borrowed"));
}
