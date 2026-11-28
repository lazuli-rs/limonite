rusty-fork 0.3.1 (MIT OR Apache-2.0), changed for limonite: `ExitStatusWrapper::unix_signal` is the Unix one on Unix
and returns `None` elsewhere (the original used the Unix one on everything but Windows, which does not build for
`wasm32-unknown-unknown`). `limonite` patches it in with `[patch.crates-io]`.
