use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;
fn main() { let mut t = 0u64; for i in 0..400_000u64 { let mut h = DefaultHasher::new(); h.write_u64(i); t = t.wrapping_add(h.finish()); } println!("{t:x}"); }
