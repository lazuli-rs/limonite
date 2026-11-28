//! limonite: the backend turns this import into its runtime's `$fillRandom`, which fills the bytes from the
//! browser's (or Node's) `crypto.getRandomValues`. The same hook serves getrandom 0.3's custom backend.
use crate::Error;
use core::mem::MaybeUninit;

extern "Rust" {
    fn __getrandom_v03_custom(dest: *mut u8, len: usize) -> Result<(), Error>;
}

pub fn getrandom_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(), Error> {
    unsafe { __getrandom_v03_custom(dest.as_mut_ptr() as *mut u8, dest.len()) }
}
