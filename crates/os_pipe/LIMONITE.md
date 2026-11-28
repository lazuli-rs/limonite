os_pipe 1.2.2 (MIT, see LICENSE), changed for limonite: the Unix code is used on Unix only (it was "everything but
Windows"), and elsewhere `pipe` and `dup_*` report `ErrorKind::Unsupported`. `limonite` patches it in with
`[patch.crates-io]`.
