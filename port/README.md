# limonite-port

JS built-ins as Rust types, for code that runs both on the web and natively. Compiled to JavaScript by
[Limonite](https://github.com/lazuli-rs/limonite), each type *is* the JS built-in, at no cost: a `Promise` is a JS
`Promise`, `queue_microtask` is `queueMicrotask`. Compiled natively, a Rust implementation keeps JS's contract, down to
the order of microtasks.

```toml
[dependencies]
port = { package = "limonite-port", version = "0.1" }
```

It has JS objects (`Obj`, `Value`, `Func`), `Array`, `Map`, `Set`, `WeakMap`, `WeakSet`, JS's object model (`Object`,
`Symbol`, `Proxy`), `Promise` and `async` over promises, microtasks, timers, `fetch` (natively with the `fetch`
feature), `URL`, `URLSearchParams` and `encodeURIComponent` (natively the WHATWG URL Standard, as browsers parse),
`RegExp` (natively an ECMAScript regex engine, so JS's semantics), and `throw` as `Err(Thrown)`.

Code that wants a browser feature chooses one of these types; Rust's `std` stays Rust's. The design, the rules each
type follows and what's built are in [PORT.md](https://github.com/lazuli-rs/limonite/blob/main/port/PORT.md).
[Lazuli](https://github.com/lazuli-rs/lazuli), a UI framework, is built on it.

## License

MIT or Apache-2.0, at your option.
