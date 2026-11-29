//! `console.warn`, `console.error`, `console.info`, `console.log`: a message and any values beside it.
//!
//! On the web each is the host's own method, looked up when called (so a test's `vi.spyOn(console, "warn")` sees
//! it), with the values as the JS values they are. Natively the message and the values go to stderr, one line.
//!
//! `set_listener` lets a program (a test) see every call, on both targets, before it is printed.
use crate::obj::Value;
use std::cell::RefCell;
use std::rc::Rc;

/// what a listener is told: the method (`"warn"`, `"error"`, `"info"`, `"log"`) and the message
pub type Listener = Rc<dyn Fn(&'static str, &str)>;

crate::thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

/// Sees every call from now on (`None`: stop).
pub fn set_listener(f: Option<Listener>) { LISTENER.with(|l| *l.borrow_mut() = f) }

fn tell(method: &'static str, message: &str) {
    let l = LISTENER.with(|l| l.borrow().clone());
    if let Some(l) = l { l(method, message) }
}

/// `console.warn(message, ...args)`
pub fn warn(message: &str, args: &[Value]) { tell("warn", message); imp::warn(message, args) }
/// `console.error(message, ...args)`
pub fn error(message: &str, args: &[Value]) { tell("error", message); imp::error(message, args) }
/// `console.error(...values)`, with no message first (`console.error(e)`)
pub fn error_values(args: &[Value]) { tell("error", ""); imp::error_values(args) }
/// `console.info(message, ...args)`
pub fn info(message: &str, args: &[Value]) { tell("info", message); imp::info(message, args) }
/// `console.log(message, ...args)`
pub fn log(message: &str, args: &[Value]) { tell("log", message); imp::log(message, args) }

#[cfg(not(limonite))]
mod imp {
    use crate::obj::Value;
    /// a value as text, as far as a Rust value can be shown without knowing its type
    fn show(v: &Value) -> String {
        macro_rules! num { ($($t:ty)*) => { $( if v.is::<$t>() { return v.get::<$t>().to_string() } )* } }
        num!(u8 i8 u16 i16 u32 i32 usize isize f32 f64 bool);
        if v.is::<String>() { return v.get::<String>() }
        if v.is::<&'static str>() { return v.get::<&'static str>().to_string() }
        if v.is::<crate::thrown::Thrown>() { return format!("{:?}", v.get::<crate::thrown::Thrown>()) }
        if v.is_undefined() { return "undefined".into() }
        "[object]".into()
    }
    fn print(message: &str, args: &[Value]) {
        let mut line = message.to_string();
        for a in args { line.push(' '); line += &show(a) }
        eprintln!("{line}");
    }
    pub fn warn(message: &str, args: &[Value]) { print(message, args) }
    pub fn error(message: &str, args: &[Value]) { print(message, args) }
    pub fn error_values(args: &[Value]) { print("", args) }
    pub fn info(message: &str, args: &[Value]) { print(message, args) }
    pub fn log(message: &str, args: &[Value]) { print(message, args) }
}

#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use crate::js::{text, thrown_to_js, value_to_js, Js};
    use crate::obj::Value;
    unsafe extern "C" {
        #[link_name = "js:= []"]
        fn arr() -> Js;
        #[link_name = "js:= ($0.push($1), undefined)"]
        fn push(a: Js, v: Js);
        #[link_name = "js:= (console.warn($0, ...$1), undefined)"]
        fn warn_(m: Js, a: Js);
        #[link_name = "js:= (console.error($0, ...$1), undefined)"]
        fn error_(m: Js, a: Js);
        #[link_name = "js:= (console.error(...$0), undefined)"]
        fn error_values_(a: Js);
        #[link_name = "js:= (console.info($0, ...$1), undefined)"]
        fn info_(m: Js, a: Js);
        #[link_name = "js:= (console.log($0, ...$1), undefined)"]
        fn log_(m: Js, a: Js);
    }
    fn args(a: &[Value]) -> Js {
        let out = unsafe { arr() };
        // a thrown value as the JS value thrown (an error object), anything else as `value_to_js` makes it
        for v in a { unsafe { push(out, if v.is::<crate::thrown::Thrown>() { thrown_to_js(v.get()) } else { value_to_js(v) }) } }
        out
    }
    pub fn warn(message: &str, a: &[Value]) { unsafe { warn_(text(message), args(a)) } }
    pub fn error_values(a: &[Value]) { unsafe { error_values_(args(a)) } }
    pub fn error(message: &str, a: &[Value]) { unsafe { error_(text(message), args(a)) } }
    pub fn info(message: &str, a: &[Value]) { unsafe { info_(text(message), args(a)) } }
    pub fn log(message: &str, a: &[Value]) { unsafe { log_(text(message), args(a)) } }
}
