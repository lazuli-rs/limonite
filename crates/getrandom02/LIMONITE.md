getrandom 0.2.17 (MIT OR Apache-2.0, see LICENSE-*), changed for limonite: on `wasm32-unknown-unknown` it uses
`src/limonite.rs` (the backend's runtime fills the bytes from `crypto.getRandomValues`) instead of refusing to build or
needing wasm-bindgen; the `js` feature is kept, empty, so crates that enable it still build. `limonite` patches it in with
`[patch.crates-io]`.
