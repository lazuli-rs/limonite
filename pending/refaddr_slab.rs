// slab's key_of, reduced (docs/REFERENCES.md): a reference into the storage comes back from one call (`get`, `Index`)
// and goes into another, which turns it into an address and subtracts the storage's base. A reference to a plain
// value, so the JS has to keep its address across both calls.
use std::ops::Index;

struct Slab { entries: Vec<u32> }
impl Slab {
    fn get(&self, key: usize) -> Option<&u32> { self.entries.get(key) }
    fn key_of(&self, present: &u32) -> usize {
        let byte_offset = (present as *const u32 as usize).wrapping_sub(self.entries.as_ptr() as usize);
        let key = byte_offset / std::mem::size_of::<u32>();
        assert!(key < self.entries.len(), "the reference points to a value outside this slab");
        key
    }
}
impl Index<usize> for Slab {
    type Output = u32;
    fn index(&self, key: usize) -> &u32 { &self.entries[key] }
}

fn main() {
    let slab = Slab { entries: vec![10, 20, 30, 40] };
    println!("{} {} {}", slab.key_of(&slab[0]), slab.key_of(&slab[2]), slab.key_of(slab.get(3).unwrap()));
    let r = &slab[1];
    println!("{} {}", slab.key_of(r), *r);
}
