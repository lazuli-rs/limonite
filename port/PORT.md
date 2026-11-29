# port: JS built-ins as Rust types

Status: started 2026-11-27. Built: JS objects (`Obj`, `Slot`, `Value`, `Func`, `MaybeStr`), `Array`, `Set`, `Map`,
`WeakMap`, `WeakSet`, JS's object model (`Object`, `PropertyKey`, `Symbol`, `Descriptor`, `Proxy`), microtasks,
timers, `Promise`, `Thrown`, a console facade, Rust `async` over promises, `URL`, `URLSearchParams`,
`encodeURIComponent` and its kin (natively the `url` crate: the WHATWG URL Standard), `RegExp` (natively `regress`, an
ECMAScript regex engine run on UTF-16, so positions are JS's), `FormData` (string values), `setInterval`, `Date.now()`.
Working name.

## Why

Code hoisted from a JS project (Lazuli, from Solid 2.0, is the first) is written close to the original JS: the same
structure, the same built-ins. Rust's std types would bake Rust's representations into it; JS types written by hand
for one target would leave the other target out. This crate gives each JS built-in one Rust type with one contract:

* **compiled to JS by limonite** (`cfg(limonite)`), the type *is* the JS built-in, at no cost: a `Promise` is a JS
  `Promise`, `queue_microtask` is `queueMicrotask`;
* **compiled natively**, a Rust implementation keeps the JS contract, down to the order of microtasks.

Every `cfg` stays inside this crate. It is general-purpose, like the compiler; Lazuli is where its decisions get
tested on real code.

## Rules

* **One contract per type, JS's.** Where JS specifies behaviour (promise job order, `Map` insertion order, SameValueZero
  keys), the native side implements exactly that, checked against Node (`tests/order.rs` quotes each JS scenario and
  Node's output).
* **Handles, as in JS.** Cloning a `Promise` (later a `Map`, an `Array`) shares it; methods take `&self`.
* **Typed where JS is not.** A handler returns `Ok(Next::Value(v))`, `Ok(Next::Promise(p))` or `Err(thrown)` (JS's
  `throw`); values are cloned for each handler, since JS hands the same value to all of them.
* **`throw` is `Err(Thrown)`**, never a panic. A `Thrown` is any value, shared, compared by identity (`same`), and
  downcast where JS would use `instanceof`. A value thrown by JS code keeps its identity when it passes through.
* **Duplicate per target only where one abstraction cannot serve both** (a data structure that must differ); code
  using it goes through an indirection type.

## The pieces so far

| Rust | JS | Native |
|---|---|---|
| `queue_microtask(f)` | `queueMicrotask` | a FIFO queue, drained before each timer callback |
| `set_timeout(f, ms)`, `clear_timeout(&t)` | `setTimeout`, `clearTimeout` | timers by due time, then by order set; below 1 ms is 1 ms (Node) |
| `set_interval(f, ms)`, `clear_interval(&i)` | `setInterval`, `clearInterval` | a timer set again one period after each run was due (or now, if that has passed); clearable from its own callback |
| `Timeout::unref()`, `Interval::unref()` | Node's `unref()` (a browser has none) | the timer no longer keeps `run()` (and `test_async`) going; it still runs when due before the loop ends |
| `Date::now()` | `Date.now()`, the global's at each call (fake timers see it) | the system clock, in whole milliseconds |
| `run()` | nothing (the host's loop) | runs the loop until nothing is left |
| `run_ready()`, `set_waker(f)` | nothing (the host's loop) | one non-blocking step for a host that owns the loop (a window): microtasks and due timers, returning when the next timer is due; the waker hears queued work |
| `Promise<T>`: `new`, `with_resolvers`, `resolve`, `reject`, `then`, `then_ok`, `catch`, `finally` | the JS Promise, holding Rust values as they are | the ECMAScript algorithm: reactions as jobs, resolving functions, the job that adopts another promise |
| `Resolvers<T>`: `resolve`, `resolve_promise`, `reject` | `resolve`, `reject` | first call wins |
| `Obj<T>` | the JS object itself (a Rust struct already is one), copied freely | `gcmodule::Cc<T>`: reference counted, with `collect()` freeing unreachable cycles; `T: Trace` says what it references |
| `Slot<T>`, `Cell<T>` | plain properties | interior mutability, single-threaded |
| `Value` (`new`, `with_eq`, `keyed`) | the JS value itself | type checked on `get`; an `Rc` for a type the collector need not see (numbers, strings), a `Cc` node for any other, the handle itself for a `keyed` object handle; traced (see below) |
| `Func<dyn Fn(..)>` (`from_rc`, `traced`) | a shared Rust closure (a JS function later) | `from_rc`: an `Rc<dyn Fn>`, not traced; `traced(captures, body)`: a `Cc` node owning the declared captures |
| `Array<T>` | a JS array (holes are `None`) | `Vec<Option<T>>` in an `Obj` |
| `Set<T>`, `Map<K, V>` | JS `Set`, `Map` | insertion order, SameValueZero keys (`Key`), live iteration as JS's |
| `WeakMap<K, V>`, `WeakSet<T>` | JS `WeakMap`, `WeakSet` | an `Object` key: the entry lives in the key object (an ephemeron, traced as the key's); any other key is held by the map until deleted (only memory differs) |
| `Object`, `PropertyKey`, `Symbol`, `Descriptor` | the JS object, key and symbol themselves; every operation `Reflect`'s | plain data: own properties in JS's key order, prototype chains, arrays with a live `length` (defined as JS's `ArraySetLength`: a bad length is a `RangeError`), getters and setters (called with the receiver as `this`, along the prototype chain; tests/accessors.rs); not yet: non-writable or non-configurable properties, a non-writable `length`, freezing (fail at once) |
| `Proxy::new(target, handler)`, `ProxyHandler` (traps default to `Reflect`) | a real JS `Proxy` whose traps call the handler | an object whose every operation goes to the handler; `ProxyHandler::trace` names what the handler holds, so handler↔target cycles are freed (while the proxy is the handler `Rc`'s one holder) |
| `Value::undefined()`, `Value::null()`, `Value::function(f)`, `.call(this, args)`, `.truthy()`, `.to_number()`, `.type_of()`, `.as_string()` | `undefined`, `null`, a real JS function (callable from JS), JS's truthiness, `Number()` and `typeof`, a JS string's text | tagged values with the same rules; `call` on a non-function is a `TypeError` |
| `json::{stringify, parse}` | `JSON.stringify`, `JSON.parse` | the same rules: own enumerable string keys in order, `undefined`/functions left out of objects and `null` in arrays, non-finite numbers as `null` |
| `FormData` (`new`, `append`, `get`, `get_all`, `has`, `set`, `delete`, `entries`, `keys`, `values`); `FormData::from_form(form, submitter)` on the web | JS's `FormData` (`new FormData(form, submitter)`, a `TypeError` for a form or submitter it rejects) | the standard's ordered list of name/value entries, a handle (a clone is the same FormData); string values only, a file entry read stops with an error saying so; `from_form` doesn't exist natively (no DOM) |
| `fetch(&Request)` → `Promise<Response>`; `Request::prepare` (`new Request(url, init)`), `Headers` | JS's `fetch` and `Request` (a relative URL resolved by the host: the page's address), the body read with `text()` | feature `fetch`: ureq (HTTP/1.1, plain http; `fetch-tls` adds rustls with the webpki roots), a thread per request, the outcome handed back on the loop by a timer polling while requests are in flight (1 to 16 ms); `prepare` is JS's checks and URL serialization (absolute URLs only); without the feature `fetch` does not exist (a compile error, never a request that quietly fails). Adds ureq, ureq-proto, http, httparse, bytes, base64, itoa, log, percent-encoding, utf8-zero (a stripped release binary grows by about 0.55 MB, and 1.9 MB more with `fetch-tls`); text bodies only (`cargo test --features fetch` adds tests/fetch_net.rs, against a local server) |
| `console::{warn, error, info, log}` | the real `console` (looked up at each call, so spies see it) | stderr |
| `Thrown`, `TypeError`, `RangeError` | any thrown value (a Rust one boxed so it comes back the same) | `Rc<dyn Any + Debug>`, not traced |
| `promise.await`, `spawn_local`, `test_async` | the same Rust executor, polling on microtasks | the same |
| `thread_local!`, `LocalKey`, `AccessError` | std's | std's; on Android every static in one per-thread table behind one pthread key (std gives each its own, and bionic has 128 per process): std's syntax and `LocalKey` API (`with`, `try_with`, `set`/`get`/`take`/`replace`, `with_borrow(_mut)`), lazy, dropped at thread exit most recently initialized first (src/tls.rs; tests/thread_local.rs, also run with `--cfg port_tls_table`) |

An `.await` of a settled promise takes two microtasks (the reaction, then the poll) where JS's `await` takes one; it is
the same on both targets. Code whose timing JS callers observe uses `then`, which is JS's exactly.

**Tests run on both targets from one file:** `cargo test` natively, `node ../bin/limonite.mjs test` compiled to JS. A test
that awaits uses `test_async`: natively it runs the event loop until the future is done; on the web it hands the
runtime's test runner a promise to wait for, and a panic in a microtask fails that test.

## Tracing (natively)

`collect()` frees what nothing reachable references, cycles included, and never anything still reachable. It runs
gcmodule's trial deletion (CPython's): each object's count minus the edges other tracked objects trace to it; what is
left over is referenced from outside. So a `Trace` impl must name exactly the handles its value owns, each once, and
tracing *through* an `Rc` shared by several holders is wrong: each holder would subtract the `Rc`'s contents again, and
an object could look unreferenced while a holder the collector cannot see still reaches it. Hence:

* **`Value`** (`new`, `with_eq`, `keyed` need `T: Trace`; on the web every type is): a `T` that cannot reference
  objects (`is_type_tracked` false: numbers, strings) sits in an `Rc`; any other in a `Cc` node shared by the clones,
  which each holder traces once and which traces the `T`. A `keyed` handle no bigger than a pointer (`Obj`, `Object`,
  `Symbol`) is stored in place, with no box: each clone owns a count of its own, so it traces like a field of that
  type (and costs no allocation: an `Object::to_value` is a count increment).
* **`Func`**: a closure's captures are invisible. `Func::from_rc` is not traced: a cycle through it is never freed (a
  leak). `Func::traced(captures, body)` declares them: the captures (`Trace`) are owned by the function's `Cc` node,
  which traces them, and `body` is `Copy` (a plain `fn`, or a closure capturing nothing), so it owns no count the node
  does not trace; it is called with the captures, then the arguments. Signatures: up to three arguments by
  reference, or one or two `Value`s, an `Option<Value>`, a `u32`, `f64` or `bool` by value (`TracedSig`; a generic
  argument by value would also match a reference, which coherence only warns about).
* **Objects** trace their prototype, their properties' values, their `WeakMap` entries and a proxy's target, and a
  proxy's handler (an `Rc`) while the proxy is its one holder.
* **`WeakMap`**: an entry under an `Object` key lives in the key (an ephemeron): a key nothing else reaches is freed with
  its entry, whatever references the map. Other keys are held by the map until deleted.
* `collect()` repeats until a pass frees nothing: what a freed object held through an untraced closure becomes
  unreachable only once that object is gone.
* **When a thread ends**, its garbage cycles are freed (a last `collect()`, while gcmodule's object space is still
  alive). What is still held then, by a thread-local destroyed after that space (one touched before the thread's
  first object), is leaked with the thread: its handles are forgotten, never dropped against the freed space
  (`src/gc.rs`; tests/teardown.rs). On Android, port's `thread_local!` statics are dropped then too, before the last
  `collect()`, whatever the order of the thread's pthread keys.

**Rule: no `Drop` impl may call a `Func` (or anything that might).** When `collect()` frees a cycle it drops the
objects' contents in no particular order, so a traced function's captures can already be gone when another object in
the same cycle is dropped; a closure called then reads freed memory (`Func::traced` reads its captures through a
pointer). Cleanup that must run code is an explicit call (`dispose`), never a destructor.

* **`Thrown`**: `Thrown::new` is not traced; `Thrown::traced(e)` (`e: Trace`) is, for an error that holds objects
  which may hold it back (Lazuli's `NotReadyError` and `StatusError` name the node that keeps them).
* **`WeakMap` keys that are `Obj<T>`**: `T: WeakKeyed`, an explicit opt-in (no specialization). The default
  (`impl WeakKeyed for T {}`) holds the key until its entry is deleted; a type that embeds an `Ephemerons` field (and
  traces it) returns it, and its entries live exactly as long as the object, as with `Object` keys.
* **`Promise`**: its value and reactions are not traced, but a pending promise whose resolving functions are all
  gone can never settle, so its reactions are dropped then (unobservable; it breaks the cycle promise → reaction →
  the state that holds the promise).

Not traced, so a cycle through it leaks: `Func::from_rc` closures (computations, effects' callbacks, the store's
setters), a settled `Promise`'s value, `Thrown::new` values, `WeakMap`s under a default `WeakKeyed` key, a proxy
handler shared by several holders.

**What this means for code on port** (checked by Lazuli's `tests/leak_survey.rs`):
* Library code whose closure captures the library's own state uses `Func::traced` (Lazuli: slot comparators,
  effect runners, `mapArray`'s compute).
* App code may use plain closures: Solid's disposal unlinks a disposed node from its sources, which breaks the
  cycles through them. The one case left: **natively, a root must be disposed.** A root dropped undisposed, whose
  effects' closures capture the signals they read, is a cycle through app closures the collector cannot see (JS
  frees it). A UI framework's mount owns its roots and disposes them; a typed API that declares closures' captures
  (a macro) would lift the rule.
* Disposal must not clear a node's closures or state: Solid 2.0 revives released (autodisposed) nodes, and doing so
  broke ~1,100 of Solid's tests when tried.

Boxes (a Rust value or a thrown Rust value that went out to JS as an object) are recognised by membership of one
`WeakSet`, never by probing the object, which would run a proxy's traps (`mark_thrown` makes an existing JS object,
such as an Error, stand for a thrown Rust value the same way).

## Known inconsistencies (natively; on the web both follow the JS value)

* `Key for Value` and `strict_eq` agree for object handles made with `Value::keyed` (`Object::to_value`, a symbol's
  `PropertyKey::to_value`, a function value: keyed by the object, as JS keys it). A `Value::with_eq(obj)` is still
  keyed by its own box natively (two such values of one `Obj` are `===` but different keys): object handles go through
  `keyed`. An `i32` 1 and an `f64` 1 are one key but not `===`.
* `Set::for_each` compacts after it finishes, so a loop over a set nested inside another loop over the same set can
  make the outer one skip entries.

## Next, as Lazuli needs them

`WeakSet`, string keys, `Symbol`, async iterators, a console facade the tests can watch, fake timers for tests,
unhandled-rejection tracking natively, `Func` as a bare JS function on the web, weak `Obj` keys natively.
