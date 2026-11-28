//! limonite: targets without pipes (processes cannot be started either); every call reports `Unsupported`.
use crate::{PipeReader, PipeWriter};
use std::io;

/// A handle that cannot exist: `dup` never succeeds here.
pub(crate) enum Never {}
impl From<Never> for PipeReader { fn from(n: Never) -> Self { match n {} } }
impl From<Never> for PipeWriter { fn from(n: Never) -> Self { match n {} } }

fn unsupported() -> io::Error { io::Error::new(io::ErrorKind::Unsupported, "pipes are not supported on this target") }
pub(crate) fn pipe() -> io::Result<(PipeReader, PipeWriter)> { Err(unsupported()) }
pub(crate) fn dup<T>(_: T) -> io::Result<Never> { Err(unsupported()) }
