wait-timeout 0.2.1 (MIT OR Apache-2.0, see LICENSE-*), changed for limonite: on targets other than Unix and Windows
`wait_timeout` reports `ErrorKind::Unsupported` instead of the crate failing to build (it is a dev-dependency of
property-testing crates). `limonite` patches it in with `[patch.crates-io]`.
