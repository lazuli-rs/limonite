//! `#[wasm]`: a function of an ordinary crate that, on the web, runs as WebAssembly while the rest of the crate is JS.
//! Natively it is the same Rust function. Spike, 2026-11-27.
//!
//! ```ignore
//! use limonite_wasm::wasm;
//! #[wasm]
//! pub fn checksum(data: &[u8]) -> u32 { /* any Rust: helpers, other crates */ }
//! // callers, on every target:
//! let n = checksum(&bytes).await;
//! ```
//!
//! * **Async everywhere.** On the web the module is fetched and instantiated on the first call, so the function is
//!   `async` there; the macro makes it `async` natively too (ready on the first poll), so callers are the same.
//! * **Two builds on the web.** `limonite build` sees the `<crate>.wasm` URL a stub left in the JS output and builds the
//!   crate's library a second time, with LLVM to `wasm32-unknown-unknown` under `--cfg limonite_wasm` (and `--cfg limonite`, so
//!   the dependency graph is the JS build's). There the macro exports each marked function; linker GC keeps those and
//!   what they reach. `<crate>.wasm` goes next to the JS output; the stub finds it with `new URL(.., import.meta.url)`.
//! * **What crosses:** integers, f32, f64, bool, `&str`, `String`, and `&[T]`, `&mut [T]` (copied back) and `Vec<T>`
//!   of integers up to 32 bits and floats, copied through the module's memory (`limonite_wasm_alloc`/`limonite_wasm_free`).
//!   Anything else is a compile error saying what crosses.
//! * **Panics.** A panic in wasm runs the hook installed by `limonite_wasm_init`, which hands the message to the glue, then
//!   traps; the glue throws the same `RustPanic` a panic in JS would (`panicked at src/lib.rs:3:5:\nmessage`), so the
//!   JS module is poisoned and `onRustPoisoned` runs. The instance is dropped; a later call (a new test) gets a fresh one.
//! * **Statics are not shared**: the wasm side has its own.
//! * **Plain Rust only.** The wasm build is compiled with `--cfg limonite` (so that crates choosing their web side by it,
//!   such as Lazuli's facade, do not pull in their native side), so a body that reaches a `js:` import (port's web
//!   side, wasm-bindgen's drop-in) fails to link; `limonite build` reports it, naming the import.
//!
//! `#[wasm(eager)]` (not built): instantiate when the JS module loads and keep the function synchronous on every
//! target. Checked by hand (no backend change needed): the stub calls a `js:once = await <glue>.load()` import, which
//! the backend prints as a top-level `await` before `$main(main)`; the call itself is the same `js:=` import as now.
//! The macro would emit a plain `fn` (native, wasm side and stub), and the glue would re-instantiate synchronously
//! (`new WebAssembly.Instance`) after a trap. The cost: the app does not start until the module is fetched and compiled.
pub use limonite_wasm_macro::wasm;

#[doc(hidden)]
pub mod __rt {
    // ---- the JS build: waiting for the module (port's Promise, so the same code awaits it in any executor)
    #[cfg(all(limonite, not(limonite_wasm)))]
    pub use port::web::Js;
    #[cfg(all(limonite, not(limonite_wasm)))]
    pub async fn ready(f: Js) {
        #[allow(improper_ctypes)]
        unsafe extern "C" {
            #[link_name = "js:= $0.ready"]
            fn loaded(f: Js) -> bool;
            // never rejects: a failed load is thrown by the call that follows, as a RustPanic
            #[link_name = "js:= $0.load()"]
            fn load(f: Js) -> Js;
        }
        if !unsafe { loaded(f) } {
            let _ = port::Promise::<bool>::from_js_decoded(unsafe { load(f) }, |_| true).await;
        }
    }

    // ---- the wasm build: memory for the glue, the result slot, and the panic hook
    #[cfg(limonite_wasm)]
    mod wasm_side {
        use std::alloc::{alloc, dealloc, Layout};
        /// memory for one argument (size 0: a dangling pointer of that alignment, as Vec uses)
        #[export_name = "limonite_wasm_alloc"]
        pub extern "C" fn limonite_alloc(size: usize, align: usize) -> *mut u8 {
            if size == 0 { return align as *mut u8 }
            let p = unsafe { alloc(Layout::from_size_align_unchecked(size, align)) };
            if p.is_null() { std::alloc::handle_alloc_error(unsafe { Layout::from_size_align_unchecked(size, align) }) }
            p
        }
        #[export_name = "limonite_wasm_free"]
        pub extern "C" fn limonite_free(p: *mut u8, size: usize, align: usize) {
            if size != 0 { unsafe { dealloc(p, Layout::from_size_align_unchecked(size, align)) } }
        }
        #[link(wasm_import_module = "limonite")]
        unsafe extern "C" { fn panicked(msg: *const u8, len: usize); }
        /// called once by the glue after instantiating: panics tell it their message before the trap
        #[export_name = "limonite_wasm_init"]
        pub extern "C" fn limonite_init() {
            std::panic::set_hook(Box::new(|info| {
                let s = info.to_string();
                unsafe { panicked(s.as_ptr(), s.len()) }
            }));
        }
    }
    /// a Vec the glue allocated with exactly `n` elements (`Vec::from_raw_parts`'s contract: alloc(n * size, align))
    #[cfg(limonite_wasm)]
    pub unsafe fn vec_from<T>(p: *mut T, n: usize) -> Vec<T> { unsafe { Vec::from_raw_parts(p, n, n) } }
    #[cfg(limonite_wasm)]
    pub unsafe fn string_from(p: *mut u8, n: usize) -> String { unsafe { String::from_raw_parts(p, n, n) } }
    /// a result Vec handed to the glue: its pointer, length and capacity, which the glue reads, copies out and frees
    #[cfg(limonite_wasm)]
    pub fn ret_vec<T>(v: Vec<T>) -> *const usize {
        struct Slot(core::cell::UnsafeCell<[usize; 3]>);
        unsafe impl Sync for Slot {}
        static RET: Slot = Slot(core::cell::UnsafeCell::new([0; 3]));
        let v = core::mem::ManuallyDrop::new(v);
        unsafe { *RET.0.get() = [v.as_ptr() as usize, v.len(), v.capacity()] }
        RET.0.get() as *const usize
    }
}
