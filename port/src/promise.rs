//! `Promise<T>`: a JS Promise on the web; natively, the ECMAScript algorithm (states, reactions as microtask jobs,
//! resolving functions, the extra job that adopts another promise), so the microtask order is JS's on both.
//!
//! Typed where JS is not: a handler returns `Ok(Next::Value(v))`, `Ok(Next::Promise(p))` (adopted, as JS adopts a
//! returned thenable), or `Err(thrown)` (JS's `throw`). Values are cloned for each handler, since JS hands the same value
//! to all of them; a `Promise` itself is a shared handle, as in JS.
use crate::thrown::Thrown;

/// What a handler (or a resolver) settles a promise with
pub enum Next<T: 'static> { Value(T), Promise(Promise<T>) }

/// A handler's result: `Ok(Next::..)`, or `Err(thrown)` for JS's `throw`
pub type Out<T> = Result<Next<T>, Thrown>;

pub use imp::{Promise, Resolvers};

impl<T: Clone + 'static> Promise<T> {
    /// `new Promise((resolve, reject) => ..)`: the executor runs at once, with the two resolving functions in one value
    pub fn new(executor: impl FnOnce(Resolvers<T>)) -> Promise<T> { let (p, r) = Promise::with_resolvers(); executor(r); p }
    /// `Promise.resolve(v)`
    pub fn resolve(v: T) -> Promise<T> { Promise::new(|r| r.resolve(v)) }
    /// `Promise.reject(e)`
    pub fn reject(e: Thrown) -> Promise<T> { Promise::new(|r| r.reject(e)) }
    /// `p.then(ok)`: a rejection passes through
    pub fn then_ok<U: Clone + 'static>(&self, ok: impl FnOnce(T) -> Out<U> + 'static) -> Promise<U> {
        self.then(ok, |e| Err(e))
    }
    /// `p.catch(err)`
    pub fn catch(&self, err: impl FnOnce(Thrown) -> Out<T> + 'static) -> Promise<T> {
        self.then(|v| Ok(Next::Value(v)), err)
    }
    /// `p.finally(f)`, with JS's extra steps (it waits for `Promise.resolve(f())` before passing the outcome on)
    pub fn finally(&self, f: impl FnOnce() + 'static) -> Promise<T> {
        let f = std::rc::Rc::new(std::cell::Cell::new(Some(f)));
        let g = f.clone();
        self.then(
            move |v| { if let Some(f) = f.take() { f() } Ok(Next::Promise(Promise::resolve(()).then_ok(move |_| Ok(Next::Value(v))))) },
            move |e| { if let Some(g) = g.take() { g() } Ok(Next::Promise(Promise::<()>::resolve(()).then_ok(move |_| Err(e)))) },
        )
    }
}

#[cfg(not(limonite))]
mod imp {
    use super::{Next, Out};
    use crate::{event_loop::queue_microtask, thrown::{Thrown, TypeError}};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    type Reaction<T> = Box<dyn FnOnce(Result<T, Thrown>)>;
    enum State<T> { Pending(Vec<Reaction<T>>), Done(Result<T, Thrown>) }

    /// A JS-style promise: a shared handle, so clones are the same promise
    pub struct Promise<T: 'static>(Rc<Shared<T>>);
    /// `resolvers`: how many resolving functions are alive. Once none is and it is pending, it can never settle, so
    /// its reactions can never run: they are dropped (not observable; JS's collector frees them the same way, and
    /// natively a reaction that reaches the promise again would otherwise be a cycle nothing frees).
    struct Shared<T> { state: RefCell<State<T>>, resolvers: Cell<usize> }
    /// not traced: a promise's value and its reactions (closures) are invisible to the collector, so a cycle through a
    /// promise is not freed (a leak)
    impl<T: 'static> crate::obj::Trace for Promise<T> { fn is_type_tracked() -> bool { false } }
    impl<T> Clone for Promise<T> { fn clone(&self) -> Self { Promise(self.0.clone()) } }

    /// The resolving functions of one promise (JS's `resolve` and `reject`): the first call settles it, the rest do
    /// nothing. Clones share that.
    pub struct Resolvers<T: 'static> { p: Promise<T>, done: Rc<Cell<bool>> }
    impl<T> Clone for Resolvers<T> { fn clone(&self) -> Self { Resolvers::of(self.p.clone(), self.done.clone()) } }
    impl<T> Resolvers<T> {
        fn of(p: Promise<T>, done: Rc<Cell<bool>>) -> Resolvers<T> { p.0.resolvers.set(p.0.resolvers.get() + 1); Resolvers { p, done } }
    }
    impl<T> Drop for Resolvers<T> {
        // (drops the reactions, never calls them: see PORT.md's rule on `Drop`)
        fn drop(&mut self) {
            let s = &self.p.0;
            s.resolvers.set(s.resolvers.get() - 1);
            if s.resolvers.get() == 0 {
                let orphaned = match &mut *s.state.borrow_mut() { State::Pending(rs) => std::mem::take(rs), State::Done(_) => vec![] };
                drop(orphaned);
            }
        }
    }

    impl<T: Clone + 'static> Promise<T> {
        /// `Promise.withResolvers()`
        pub fn with_resolvers() -> (Promise<T>, Resolvers<T>) {
            let p = Promise(Rc::new(Shared { state: RefCell::new(State::Pending(vec![])), resolvers: Cell::new(0) }));
            (p.clone(), Resolvers::of(p, Rc::new(Cell::new(false))))
        }
        /// `p.then(ok, err)`
        pub fn then<U: Clone + 'static>(&self, ok: impl FnOnce(T) -> Out<U> + 'static, err: impl FnOnce(Thrown) -> Out<U> + 'static) -> Promise<U> {
            let (p, r) = Promise::<U>::with_resolvers();
            // PromiseReactionJob: the handler's result resolves the derived promise
            self.react(Box::new(move |o| r.settle(match o { Ok(v) => ok(v), Err(e) => err(e) })));
            p
        }
        /// the same promise (as `Promise.resolve(p)` returns `p` itself)
        pub fn same(&self, other: &Promise<T>) -> bool { Rc::ptr_eq(&self.0, &other.0) }
        /// a reaction: queued as a job once settled (at once if it is)
        fn react(&self, f: Reaction<T>) {
            let mut s = self.0.state.borrow_mut();
            match &mut *s {
                State::Pending(rs) => rs.push(f),
                State::Done(o) => { let o = o.clone(); drop(s); queue_microtask(move || f(o)) }
            }
        }
        fn settle_now(&self, o: Result<T, Thrown>) {
            let rs = match std::mem::replace(&mut *self.0.state.borrow_mut(), State::Done(o.clone())) { State::Pending(rs) => rs, State::Done(_) => unreachable!() };
            for f in rs { let o = o.clone(); queue_microtask(move || f(o)) }
        }
    }

    impl<T: Clone + 'static> Resolvers<T> {
        /// `resolve(v)`
        pub fn resolve(&self, v: T) { if !self.done.replace(true) { self.p.settle_now(Ok(v)) } }
        /// `resolve(promise)`: adopts its outcome, one job later (NewPromiseResolveThenableJob), so two ticks later
        /// than a value would land
        pub fn resolve_promise(&self, q: Promise<T>) {
            if self.done.replace(true) { return }
            if q.same(&self.p) { return self.p.settle_now(Err(Thrown::new(TypeError("Chaining cycle detected for promise".into())))) }
            // `q.then(resolve, reject)` one job later, with fresh resolving functions for the same promise (made now,
            // so the promise has live resolvers while the job is queued)
            let r = Resolvers::of(self.p.clone(), Rc::new(Cell::new(false)));
            queue_microtask(move || {
                let r2 = r.clone();
                q.react(Box::new(move |o| match o { Ok(v) => r.resolve(v), Err(e) => r2.reject(e) }));
            })
        }
        /// `reject(e)`
        pub fn reject(&self, e: Thrown) { if !self.done.replace(true) { self.p.settle_now(Err(e)) } }
        pub(crate) fn settle(&self, o: Out<T>) {
            match o { Ok(Next::Value(v)) => self.resolve(v), Ok(Next::Promise(q)) => self.resolve_promise(q), Err(e) => self.reject(e) }
        }
    }
}

#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use super::{Next, Out};
    use crate::js::{closure1, dec, enc, thrown_from_js, thrown_to_js, Js};
    use crate::thrown::Thrown;
    use core::marker::PhantomData;

    /// A JS `Promise` holding Rust values as they are
    pub struct Promise<T: 'static> { js: Js, dec: Option<fn(Js) -> T>, _t: PhantomData<fn() -> T> }
    impl<T> Clone for Promise<T> { fn clone(&self) -> Self { Promise { js: self.js, dec: self.dec, _t: PhantomData } } }
    /// JS's `resolve` and `reject` for one promise
    pub struct Resolvers<T: 'static> { js: Js, _t: PhantomData<fn() -> T> }
    impl<T> Clone for Resolvers<T> { fn clone(&self) -> Self { Resolvers { js: self.js, _t: PhantomData } } }

    unsafe extern "C" {
        #[link_name = "js:= (() => { let res, rej; const p = new Promise((a, b) => { res = a; rej = b; }); return [p, { res, rej }]; })()"]
        fn with_resolvers_() -> Js;
        #[link_name = "js:= $0[0]"]
        fn first(v: Js) -> Js;
        #[link_name = "js:= $0[1]"]
        fn second(v: Js) -> Js;
        #[link_name = "js:= $0.res($1)"]
        fn res(r: Js, v: Js);
        #[link_name = "js:= $0.rej($1)"]
        fn rej(r: Js, e: Js);
        // a handler's result: the value (a promise is adopted, as JS does), or a box saying what to throw
        #[link_name = "js:= $0.then((v) => { const r = $1(v); if (r !== null && typeof r === \"object\" && (globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet()).has(r)) throw r[\"@port/throw\"]; return r; }, (e) => { const r = $2(e); if (r !== null && typeof r === \"object\" && (globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet()).has(r)) throw r[\"@port/throw\"]; return r; })"]
        fn then_(p: Js, ok: Js, err: Js) -> Js;
        #[link_name = "js:= ((b) => ((globalThis[Symbol.for(\"port.throwBoxes\")] ??= new WeakSet()).add(b), b))({ \"@port/throw\": $0 })"]
        fn throw_box(e: Js) -> Js;
    }
    fn out_to_js<U>(o: Out<U>) -> Js {
        match o { Ok(Next::Value(u)) => enc(u), Ok(Next::Promise(p)) => p.js, Err(e) => unsafe { throw_box(thrown_to_js(e)) } }
    }

    impl<T: Clone + 'static> Promise<T> {
        pub fn with_resolvers() -> (Promise<T>, Resolvers<T>) {
            let pair = unsafe { with_resolvers_() };
            unsafe { (Promise { js: first(pair), dec: None, _t: PhantomData }, Resolvers { js: second(pair), _t: PhantomData }) }
        }
        pub fn then<U: Clone + 'static>(&self, ok: impl FnOnce(T) -> Out<U> + 'static, err: impl FnOnce(Thrown) -> Out<U> + 'static) -> Promise<U> {
            let (mut ok, mut err) = (Some(ok), Some(err));
            let d = self.dec;
            let okf = closure1(move |v: Js| out_to_js(ok.take().expect("a promise handler runs once")(match d { Some(d) => d(v), None => dec::<T>(v) })));
            let errf = closure1(move |e: Js| out_to_js(err.take().expect("a promise handler runs once")(thrown_from_js(e))));
            Promise { js: unsafe { then_(self.js, okf, errf) }, dec: None, _t: PhantomData }
        }
        pub fn same(&self, other: &Promise<T>) -> bool { unsafe extern "C" { #[link_name = "js:= $0 === $1"] fn eq(a: Js, b: Js) -> bool; } unsafe { eq(self.js, other.js) } }
        /// the JS promise itself
        pub fn as_js(&self) -> Js { self.js }
        /// a JS promise (or thenable's promise) from JS code: for a `Promise<Value>`, its plain JS values arrive as
        /// `JsAny` values
        pub fn from_js(js: Js) -> Promise<T> { Promise { js, dec: None, _t: PhantomData } }
        /// a JS promise whose plain JS values become `T`s with `decode`, inside its own reactions (no extra microtask)
        pub fn from_js_decoded(js: Js, decode: fn(Js) -> T) -> Promise<T> { Promise { js, dec: Some(decode), _t: PhantomData } }
    }
    impl<T: Clone + 'static> Resolvers<T> {
        pub fn resolve(&self, v: T) { unsafe { res(self.js, enc(v)) } }
        pub fn resolve_promise(&self, q: Promise<T>) { unsafe { res(self.js, q.js) } }
        pub fn reject(&self, e: Thrown) { unsafe { rej(self.js, thrown_to_js(e)) } }
    }
}
