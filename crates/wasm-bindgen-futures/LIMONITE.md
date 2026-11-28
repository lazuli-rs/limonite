Not a copy: a small replacement for wasm-bindgen-futures 0.4 (MIT OR Apache-2.0, the original's license) with the same
names. So far: `spawn_local` (tasks polled from the microtask queue), `JsFuture` (a Promise as a future) and
`future_to_promise`. A panic in a task ends the program, as under `panic = "abort"`. `limonite` patches it in with
`[patch.crates-io]`.
