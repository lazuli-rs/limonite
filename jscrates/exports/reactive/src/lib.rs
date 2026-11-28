//! A dependency with exports of its own: only what the library re-exports reaches JS.
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn version() -> String { "reactive 0.1".into() }

#[wasm_bindgen]
pub fn not_reexported() -> u32 { 1 }

#[wasm_bindgen]
pub struct Counter { n: u32 }

#[wasm_bindgen]
impl Counter {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Counter { Counter { n: 0 } }
    pub fn incr(&mut self) -> u32 { self.n += 1; self.n }
}

pub mod extra {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    pub fn from_glob() -> u32 { 9 }
}
