# Async: design

Status: stage 1 built (`#[js::async_fn]`, [crates/js_macro.rs](crates/js_macro.rs)); tested by
[jstests/async.rs](jstests/async.rs) under node and by [examples/async_card.rs](examples/async_card.rs) in Chrome
(`node web/async.mjs`). Stage 2 is built (2026-11-26): the backend compiles Rust `async`, and the
`wasm-bindgen-futures` drop-in runs Rust futures on the JS event loop and awaits Promises (see "Stage 2: what is built"
below).

Decisions (2026-11-25):

1. Rust futures keep Rust's semantics. JS-style async is a separate, named opt-in, like `JsMap` (DESIGN 7.1).
2. The opt-in comes first: `#[js::async_fn]`, compiled to a JS `async function`. It needs no executor and no state machine.
3. Rust `Future` support comes second, when a crate needs it. Its bridge to JS is a drop-in replacement for
   `wasm-bindgen-futures`, together with the `js-sys` and `wasm-bindgen` types it uses, so that existing crates work
   through `[patch.crates-io]`.

Nothing async reaches a bundle unless the program uses it: the backend compiles only what `main` can reach.

## Stage 1: `#[js::async_fn]`

```rust
#[js::async_fn]
async fn load(url: String) -> String {
    let resp = fetch(&url).await;
    resp.text().await.to_uppercase()
}
```

The output reads like hand-written JS:

```js
async function load(url) {
  const resp = await fetch(url);
  return (await resp.text()).toUpperCase();
}
```

**How.** A proc-macro sees the tokens before type checking. The function becomes a plain one returning `js::Promise<T>`,
which calls an inner function holding the body. The inner function is marked `#[link_section = "js:async"]`, and each
`.await` in it becomes `.__js_await()`, a method only `js::Promise` has. rustc sees ordinary functions, so no coroutine
is made. The backend prints the inner function as `async function` and `__js_await` as `await`. The macro reuses the
user's tokens, so panic locations and compile errors point at their code.

**Rules, all checked when compiling:**

* Only JS Promises (`js::Promise<T>`) can be awaited. Awaiting a Rust future is a type error, not a change in behavior.
* `.await` works only directly in the function body. In a closure or a helper it is a compile error from the backend.
* Arguments must be owned or `'static`. The caller gets its Promise back at once while the function keeps running, so a
  borrowed `&str` could otherwise change underneath it. `spawn_local` has the same rule.
* Calling one returns `js::Promise<T>`. Rust code awaits it inside another `#[js::async_fn]`, or attaches a callback.
* Shared state goes through `Cell` and `RefCell`. Other JS (a click handler) can run at each `await`, so a `borrow_mut()`
  held across one panics loudly. That is the same check that guards re-entrant callbacks today.
* A panic rejects the Promise. The reason is Rust's panic text, location included.
* Methods taking `self` are not supported yet (a compile error).

**Backend work:**

* Print the marker as `await` and the function as `async function`.
* Never inline an async function into a synchronous caller.
* Treat `await` as a point where anything can change, so no optimizer pass moves a value or a read across it.
* Drops at the end of the function run after the last `await`, as written.

**Tests** (expected output under node; nothing to compare with in LLVM):

* ordering against `Promise.resolve().then(...)`;
* a rejection becoming `Err`;
* two calls running interleaved;
* `RefCell` held across an `await` while another task touches it (must panic);
* drop order;
* a panic inside, rejecting the Promise.

Then an async version of the Solid card: a button that fetches and shows the result, run in Chrome like the existing card.

## Stage 2: Rust futures

Before MIR reaches a backend, rustc turns every `async fn` and `async {}` into a coroutine: a state type holding the
current state and the locals that live across an `.await`, and a resume body that is ordinary MIR switching on the
state. Dropping a future part-way runs a second generated body. The backend has to compile:

1. **The state type.** Its layout is like an enum whose variants share and overlap fields. In JS it is one class: `$state`
   and one field per saved local.
2. **State reads and writes.** `Discriminant` and `SetDiscriminant` on a coroutine read and write `$state`.
3. **The drop body**, for futures dropped before they finish (cancellation, `select!`, timeouts).

Borrows across an `.await` point into the state object. JS objects never move and `Pin` already promises the state does
not, so `Pin` compiles to nothing.

**Tests** run against LLVM like everything else. Each test brings a small executor (a loop around `poll` with a no-op
`Waker`), so the same program runs under `wasm32-wasip1` and here. Cases: early return, `?` in async, loops with awaits,
borrows across awaits, dropping a future part-way (drop order printed), boxed recursive futures, `join!`/`select!` from
`futures-util`, async closures. `futures-util` gets a survey row.

**The bridge: drop-in crates.** Replacements, built on our `js:` imports, with the same crate names and public API:

* `wasm-bindgen-futures`: `spawn_local` (a task whose `wake` queues one `poll` with `queueMicrotask`), `JsFuture` (the first
  poll attaches `.then`/`.catch`, which store the result and wake the task), `future_to_promise`.
* The parts of `js-sys` and `wasm-bindgen` it uses: `JsValue`, `Promise`, `JsCast`.

An app swaps them in with `[patch.crates-io]`. That also opens the other crates with JS backends written for
wasm-bindgen: chrono's `wasmbind` feature, getrandom's `wasm_js` backend, uuid's `js` feature.

**Tests:** node, expected output. A task woken twice before it runs is polled once, a dropped `JsFuture` does not leak its
callback, and a rejection becomes `Err`. Then the survey's wasm-bindgen-using crates, through the patch.

### Stage 2: what is built (2026-11-26)

* **Coroutines.** An `async fn` or `async {}` is a class named after its function (`sum$future`) with `$tag` (the
  state: 0 not started, 1 finished, 2 panicked, 3 and up the awaits) and a field per value it was made from and per
  local saved across an await, named after the Rust variable. Its poll function is ordinary JS on `$tag`. Futures
  dropped part-way drop what their state holds. Async closures and async trait methods work; `dyn Future` vtables
  point at the poll function. Polling a finished future panics with std's message.
* **Irreducible control flow.** An await inside a loop makes the poll function enter the loop in the middle, which
  the structurizer (one entry per loop) refused. Such loops now get a new header that switches on where to go
  ([compiler/src/tree.rs](compiler/src/tree.rs), `reducible`); functions without such loops are unchanged.
* **Tests**: [tests/async_basic.rs](tests/async_basic.rs) (awaits, loops, `?`, borrows across awaits, dropping
  part-way) and [tests/async_exec.rs](tests/async_exec.rs) (an executor with real wakers, a oneshot channel, boxed
  recursion, `dyn Future`, async closures and trait methods, a select that drops the loser), both against LLVM.
* **The `futures` crate's own suite** (58 test files) is in the survey: 195 of 237 the same as LLVM. What is left is
  `ThreadPool` and other tests that spawn threads (they fail at `spawn`, as on the web), 4 that need unwinding, size
  checks that only run on 64-bit, and one test of the futures 0.1 compatibility layer, which keeps function pointers
  as integers.
* **The wasm-bindgen-test drop-in** runs async tests on a small executor, and fails a test with a clear message when it
  waits for a Promise or a timer.

Found on the way, in code that is not async (each with a test): repeated identical assertions on a call were merged
into one, so `assert!(it.next().is_some())` twice called `next` once ([tests/repeatcheck.rs](tests/repeatcheck.rs));
facts about a static survived writes to it ([tests/staticfacts.rs](tests/staticfacts.rs)); `Ok` as a function of a
`Result<(), E>` returned `undefined` ([tests/ctorfns.rs](tests/ctorfns.rs)); `Result<Never, ()>` read its
discriminant as `Ok` ([tests/neverresult.rs](tests/neverresult.rs)); fresh raw memory holding an array of structs
(std's channel blocks) had holes instead of blank structs. Test programs now give every thread-local its initial
value before each test, as libtest's thread per test does, so one test's state (an executor's "entered" flag left by
a panic) does not leak into the next.

**The bridge**, [crates/wasm-bindgen-futures](crates/wasm-bindgen-futures): `spawn_local` makes a task whose waker queues
one poll with `queueMicrotask` (a task woken twice before it runs is polled once); `JsFuture::from(promise)` attaches
`.then` handlers that store the outcome and wake the waiting task, a rejection becoming `Err`; `future_to_promise` makes a
Promise with its resolve and reject functions and settles it from a task. A panic in a task ends the program with std's
message and exit code 101, and no later task runs, as under `panic = "abort"`. js-sys gained `Promise`. Tests:
[jscrates/futures](jscrates/futures) and [jscrates/futures-panic](jscrates/futures-panic), cargo projects that the
harness builds with `limonite build` and checks against their expected output.

**web-sys** works through the wasm-bindgen drop-in, which translates `#[wasm_bindgen] extern` blocks, string enums
(they cross to JS as their strings) and has `Closure` and `Clamped`. All of web-sys 0.3.107, every one of its 1,725
features, compiles. [web/websys.mjs](web/websys.mjs) builds [web/apps/websys](web/apps/websys) and checks it in
headless Chrome: the DOM, classes and styles, click and input events, a timer and an animation frame from Rust
closures, `fetch` with a `RequestInit` (a dictionary and a string enum) awaited as a Rust future, and canvas pixels;
the bundle is about 16 KB brotli. [jscrates/bindgen](jscrates/bindgen) checks the extern-block translation under node.

**`JsStream`** (wasm-bindgen-futures' `stream` module, behind its `futures-core-03-stream` feature) turns a JS async
iterator into a Rust `Stream`; js-sys gained `AsyncIterator` ([jscrates/stream](jscrates/stream)).

**Poisoning** (DESIGN.md 6): a Rust closure handed to JS (an event handler, a Promise callback) is wrapped so that,
once Rust code has panicked and JS caught the panic, every later call from JS into Rust throws `RustPoisoned` at once,
carrying the first panic's message. Under `panic = "abort"` the panic may have left Rust's state half-changed (a
`RefCell` still borrowed), so running more Rust would only report a confusing second error
([jscrates/poison](jscrates/poison)).

**`thread::sleep`** blocks for real where the host allows it: `Atomics.wait` under Node, Bun and Deno, and in a web
worker of a cross-origin isolated page. On a browser's main thread, or a page without `SharedArrayBuffer`, it panics
at once and says why; there, await a timer instead. [web/websys.mjs](web/websys.mjs) checks both in Chrome.

## With Solid

Solid 2 takes async as Promises (and async iterables): a computation may return one, and `<Loading>`, `isPending`,
`latest`, `refresh` and `action` handle the wait. Both stages produce Promises, so both work in components:
`#[js::async_fn]` directly, and Rust futures through `future_to_promise`.

* **Cancellation.** When a computation re-runs, Solid ignores the old Promise, but the work behind it runs to the end. A
  Rust future can be dropped instead, which stops it and runs its destructors. The Solid binding for stage 2 should drop
  the previous future when a computation re-runs.
* **Tracking** is Solid's usual rule in both stages: signals read before the first `await` are tracked, later reads are not.

## Not covered

* Tokio and other runtimes that need threads or OS I/O. Their sync primitives (channels, `Mutex`) may work.
* `block_on` in browser code: the main thread cannot block.
* Generators (`function*`) as a more readable form of Rust futures. Rust futures are lazy and can be abandoned, like
  generators, so the mapping keeps their semantics. But rustc gives the backend the body after it has become a state
  machine, so producing generators would mean rebuilding the structure. Not planned.
