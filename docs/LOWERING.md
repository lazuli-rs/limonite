# Port code as close to the original JS as it can be, and fast natively

Status: proposed 2026-12-02. Nothing here is built. It needs the user's decision and Lazuli's input before any of it
changes `port/` (shared with Lazuli: CLAUDE.md).

Limonite's main use is porting JS frameworks and libraries to Rust, so they run natively everywhere and as plain JS
on the web. The port's JS should be close to the original's in size and speed, and the same Rust should be fast
natively; nobody should write the code twice. This note says what stands between port code and that, from two
experiments, and proposes what to change.

## What the experiments showed

`evidence/floating-ui/` (a port written against JS objects: `port::Value` and a helper layer, `support.rs`) and
`evidence/signals/` (a typed port: `Obj<Node>`, `Cell` and `Slot` fields, values as `port::Value`).

| | the original | the port through Limonite |
|---|---|---|
| Floating UI's core, minified (brotli) | 11.0 KB (4.0) | 206.0 KB (43.1) |
| Floating UI, per `computePosition` | 3–4 µs | ~120 µs |
| Solid's signals, a three-workload program, minified (brotli) | 25.1 KB (9.7) | 127.8 KB (32.8) |
| signals, µs per round: wide / deep / many effects | 34 / 131 / 220 | 28 / 290 / 440 |

Natively, lazuli-signals runs the same workloads in 39 / 198 / 285 µs, against Sycamore's 8.6 / 38 / 48 (Solid 2 does
far more than Sycamore: some of that is features).

Lowered by hand from the Rust (not from the original), as a compiler would if it knew what the Rust's types mean:
Floating UI's `detectOverflow`, `flip`, `computePosition` and two helpers come to 3.8 KB against the original's 3.5 KB
(Limonite: 39.5 KB), at the original's speed, agreeing on 4,000 cases; signals' `setSignal` to 927 B against Solid's
700 B (Limonite: 2,275 B). So the distance is not in the Rust. It is in what the compiler doesn't know.

What it needed to know, in both ports, is the same short list, and almost all of it is about port's own types:

1. `port::Value` is the JS value on the web.
2. A `port::Func` is a JS function: a call is a call, `same` is `===`.
3. A `port::thread_local!` is a module variable on the web; one whose initializer is pure is made at load.
4. `?` on `Result<_, Thrown>` is a JS exception passing through.
5. An `async fn` whose future becomes a promise at once is an `async function`.
6. A helper that stands for a JS construct (floating-ui's `get` is `.k`, `object` is `{}`, `rest` is `...r`, `awaited`
   is `await`, `sort` is `Array#sort`) is that construct.
7. An enum whose variants' payloads differ by JS class needs no wrapper object.

None of these needs a macro, and none needs guessing what code means from its shape: 1, 2, 3 and 6 are port's to
state (once, in port), 4, 5 and 7 the compiler can prove from types. The same types cost natively: a native profile of
lazuli-signals (workload B) is 41% Solid's logic, then allocation 16% (each `Value` a heap box), thread-locals 13% (each
of Solid's module variables looked up through `_tlv_get_addr` on macOS), closure shims 11%, gcmodule's counts 9%.

## What we want

* The Rust stays as it is written today (or gets simpler): idiomatic, typed where the port is typed.
* On the web, the output of each construct above is the JS construct: the hand-lowered sizes and speeds are the target.
* Natively, no slower anywhere, and faster where port's types cost (Sycamore's numbers are the reference for signals).
* No unstable features in `port/` (CLAUDE.md), and Rust's behaviour kept: where the JS form differs from the Rust's
  literal behaviour, it is because the type says it is the JS construct (item 6), not by accident.
* One change at a time, each measured on both experiments, the harness, the survey, port's tests and Lazuli's checks.

## The changes

### 1. `port::Value` as the JS value (web), and without a box for small values (native)

Today, on the web, a `Value` is an object `{v, ty, eq}`: a number is wrapped, every `clone()` copies the object
(`Value.$copy`), every `get::<i32>()` compares type ids. Natively it is `{Inner, TypeId, eq}`, and `Inner` is an `Rc`,
a `Cc` node or a small handle: each number a heap allocation.

* **Web:** a `Value` is the JS value itself. `undefined`, `null`, numbers, booleans, strings, JS objects and functions are
  themselves; a Rust value that isn't one of those (a struct put in a `Value` with `Value::new`) is a small wrapper
  object that carries its type id. `clone()` is nothing; `is::<f64>()` is `typeof v === "number"`; `strict_eq` is
  `===`; `truthy()` is `!!v`; `JsAny` disappears (every JS value already is one). `Value::with_eq` of a plain type
  keeps today's meaning: two `with_eq(1)` are `===`.
* **Native:** `Inner` gains inline variants for `undefined`, `null`, booleans, numbers and short strings, so making and
  cloning them allocates nothing; the rest stays as today.
* **API:** unchanged, but for what reads a value's Rust type when a JS value could look the same: a `Value::new(5i32)`
  and a JS number `5` become indistinguishable on the web (both a number). The rule on the web: a number answers
  `is::<T>()` and `get::<T>()` for every numeric `T` that holds it exactly (so every number is an `f64`, `5` is also
  an `i32`, `u32`, `usize`...); a string answers `String` and `&'static str`; a boolean `bool`. Natively a `Value`
  keeps its Rust type, as today. Lazuli checked its crates (2026-12-02): no checks on `i32`; the router's
  `is::<f64>()` on a JS timestamp and an array's length want exactly this rule; signals' `String` / `&'static str`
  cases are both empty-string checks and collapse harmlessly; the `bool` checks are unaffected; typed payloads
  (`Accessor`, `Item<T>`, ...) are structs, which keep their type on both targets.
* **Risk:** the largest change here, in port's most used type. It goes first because most of the rest builds on it.

### 2. `port::Func` as a JS function

Today a `Func<dyn Fn>` is a trait object: a call is `$dynTailFn(f)(..)`, identity is `$exposeAddr($dynRaw(..))` on
both sides. On the web it becomes the JS function (a closure is an arrow function already): a call is a call, `same`
is `===`. Natively nothing changes. Limonite already builds closures as arrows; the work is the representation of
`Func` (port) and of calls through it (the backend).

### 3. `port::thread_local!` as module variables (web), fewer lookups (native)

On the web, Limonite runs one thread; a `thread_local!` is a module variable. Today an access goes through a cell
(`writeHook.$v`), and one with a lazy initializer checks `state === 1` and makes a `FieldRef` on every access. The
backend can give a `LocalKey` a plain module binding, initialized at load when the initializer is a constant or pure
(the compiler can tell: no calls, or calls it knows are pure), lazily otherwise.

Natively, each access is a TLS lookup (on macOS a call to `_tlv_get_addr`). Grouping a module's statics into one
`thread_local!` struct (port's `port_tls_table` does this on Android already) makes it one lookup per access instead
of one per variable; `const` initializers avoid the lazy check. Measured on lazuli-signals before choosing.

### 4. `?` on JS exceptions as JS exceptions (the compiler)

For `Result<T, E>` where `E` stands for a JS exception (port's `Thrown`, wasm-bindgen's `JsValue` and `JsError`), on
the web: a function returning `Result<T, E>` returns `T` or throws `E`; `?` on such a result is no code at all; a
caller that looks at the `Result` (`match`, `map_err`, `unwrap_or`, storing it) gets it back through a `try`/`catch`
around that one call. Other error types keep today's output: throwing costs 3–5x more when errors are frequent
(measured: 37 against 12 ns per call at 1 error in 10, 100 against 18 at 1 in 2), right for exceptions, wrong for
nom's backtracking. Natively nothing changes.

Drops on the error path: a `?` that returns past a value with a `Drop` impl must still run it. The backend knows
which locals have drop glue; where there is one, that exit keeps today's form (or gets a `finally`).

### 5. `async fn` as `async function` (the compiler)

An `async fn` whose future is handed to a promise at once (port's `spawn_promise`, wasm-bindgen-futures'
`future_to_promise`, an exported `async fn`) and that awaits only JS promises or other such functions becomes a JS
`async function` with `await`. A future polled by hand, raced, or dropped before it finishes stays a state machine.
Small timing differences against today: the body starts at once (today: on port's event loop), and every `await`
takes a microtask. Both are what JS does; this needs its own note before it is built (ASYNC.md is where it goes).

### 6. A vocabulary of JS constructs in port

floating-ui's `support.rs` is a vocabulary of JS constructs written in Rust: `get`, `get_opt`, `set`, `object`,
`spread`, `rest`, `destructure`, `call`, `call_method_opt`, `awaited`, `array`, `array_items`, `sort`, `nullish`, `or`.
Kobalte's port has its own (`lazuli::props`). Each would be in port, with a native body (today's) and, under
`cfg(limonite)`, a `js:` template (Limonite's existing mechanism: `#[link_name = "js:= ..."]`), so `get(&v, "x")?` is
`v.x` on the web. With 1 and 4, that is the whole of what the hand-lowering of floating-ui needed. Taking JS's
construct means taking its exact behaviour: the order its getters run in, its error messages, its microtasks.

This is the only change that adds API to port. Lazuli's ports would move to it from their own helpers, the leaves
only (Lazuli, 2026-12-02): `lazuli::props::get`, the object-literal part of `props!` (data properties and `get key()`
getters) and Kobalte's call and access helpers forward to port's; Solid's own rules (`merge` as mergeProps, `omit` and
`split` as splitProps, the rest spread) stay Lazuli's, built on port's helpers.

### 7. Enums without a wrapper (the compiler)

An enum whose variants' payloads are told apart by their JS class (`WriteSubject::Node(N)` against `Store(..)`) is
its payload: no wrapper object, `match` is `instanceof`. The compiler checks that the classes are disjoint; a variant
carrying a `Value` (any JS value) keeps its tag.

## What this leaves

* The runtime code Solid has no counterpart for: core's formatting behind panic messages, port's own sort, closure
  call shims. Panic messages are a policy question (DESIGN.md: fail fast with a clear message); the rest shrinks with 1,
  2 and 6.
* `Vec<Value>` used as a JS array (floating-ui builds one and copies it into an array): port's `Array` is that type
  already; the porting guide can say so before the compiler learns it.
* Code outside both experiments: other ports, other styles. That is where the corpus (ROADMAP: size and speed) comes
  in: which idioms still lower badly once 1–7 are in, measured the same way.

## Order

1. `Value` (1), web and native, behind no flag: it is a representation, and the harness, port's tests and Lazuli's
   checks say whether it holds. Measured on both experiments.
2. `Func` (2) and `thread_local!` (3).
3. `?` on exceptions (4), in the backend; the floating-ui and signals numbers again.
4. The vocabulary (6), with Lazuli: its ports move from `support.rs` and `lazuli::props` to port's.
5. Enums (7), then async (5), each after its own short note.

## Questions

* For the user: is the order right, and is item 6 (new API in port, which Lazuli's ports move to) the right way to
  state the meaning of JS-construct helpers, rather than a macro?
* For Lazuli (answered 2026-12-02, folded into items 1 and 6): what tells primitive `Value`s apart, and how much of
  `lazuli::props` fits item 6.
